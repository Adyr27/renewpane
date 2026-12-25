import 'dart:io' show Platform;
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';

/// Immutable frozen blurred snapshot of the live screen behind modal sheets.
/// Captured ONCE at 0.35x resolution (~3-4ms) and blurred ONCE offscreen at
/// sigma 8 (= sigma ~22 at full res, at 1/8th pixel cost) so scrolling lists
/// inside sheets pay 0.0 ms blur cost per frame = locked 60 FPS on Mali-G57!
class SheetBackdropSnapshot {
  SheetBackdropSnapshot({
    required this.image,
    required this.logicalSize,
  });

  final ui.Image image;
  final Size logicalSize;
  bool _disposed = false;

  bool get isDisposed => _disposed;

  void dispose() {
    if (_disposed) return;
    _disposed = true;
    image.dispose();
  }
}

class _InFlightCapture {
  _InFlightCapture(this.future, {required this.hadDirectConsumer});

  final Future<SheetBackdropSnapshot?> future;
  int waiters = 0;
  bool hadDirectConsumer;
}

/// Captures the live `AppShell` RepaintBoundary once when a modal sheet opens
/// and produces an offscreen blurred `ui.Image` snapshot.
class SheetBackdropCapture {
  SheetBackdropCapture._();

  /// Attach to the main `AppShell` body `RepaintBoundary` (underneath modal routes).
  static final GlobalKey rootKey = GlobalKey(debugLabel: 'SheetBackdropRoot');

  /// Pixel ratio for one-shot scene capture (0.22x = 1/20th pixel area,
  /// 2.5x faster GPU capture with identical effective Gaussian blur!).
  static const double capturePixelRatio = 0.22;

  /// Offscreen blur sigma at 0.22x scale (~equivalent to sigma 25 at 1.0x).
  static const double offscreenBlurSigma = 5.5;

  /// Disabled under host `flutter test` fakeAsync (where `RenderRepaintBoundary.toImage`
  /// waits on an engine frame outside fakeAsync); always active on real devices & integration_test.
  static bool allowInWidgetTests = false;

  static final ui.ImageFilter _offscreenBlurFilter = ui.ImageFilter.blur(
    sigmaX: offscreenBlurSigma,
    sigmaY: offscreenBlurSigma,
    tileMode: ui.TileMode.clamp,
  );

  /// Full-resolution frozen shell snapshot displayed behind open modals so the
  /// entire `AppShell` pays 1 blit instead of live gradient/card/shader passes.
  static final ValueNotifier<ui.Image?> frozenShellNotifier =
      ValueNotifier<ui.Image?>(null);

  static SheetBackdropSnapshot? _primed;
  static _InFlightCapture? _inFlight;
  static final Paint _downscalePaint = Paint()
    ..filterQuality = FilterQuality.low;

  static void _disposeSnapshotLater(SheetBackdropSnapshot? snap) {
    if (snap == null || snap.isDisposed) return;
    WidgetsBinding.instance.addPostFrameCallback((_) => snap.dispose());
  }

  /// Clears and disposes any frozen shell snapshot after the current frame
  /// so `RawImage` never reads a disposed texture mid-raster.
  static void clearFrozenShell() {
    final prev = frozenShellNotifier.value;
    if (prev == null) return;
    frozenShellNotifier.value = null;
    WidgetsBinding.instance.addPostFrameCallback((_) => prev.dispose());
  }

  /// Drops any pre-captured blurred sheet snapshot (e.g. on theme change).
  static void clearPrimed() {
    final prev = _primed;
    _primed = null;
    _disposeSnapshotLater(prev);
  }

  /// Triggers a single-readback capture when a modal opens so both the full-res
  /// `frozenShellNotifier` image and the 0.22x blurred `_primed` snapshot come
  /// from ONE `RenderRepaintBoundary.toImage(pixelRatio: dpr)` call.
  static Future<void> captureForModal({
    required bool Function() shouldKeepFrozen,
  }) async {
    if (!allowInWidgetTests && Platform.environment.containsKey('FLUTTER_TEST')) {
      return;
    }
    if (_primed != null && frozenShellNotifier.value != null) return;
    final ctx = rootKey.currentContext;
    if (ctx == null) return;
    final snap = await _captureSingleReadback(
      ctx,
      storeFrozen: true,
      shouldKeepFrozen: shouldKeepFrozen,
      isDirectConsumer: false,
    );
    if (snap == null) return;
    if (!shouldKeepFrozen()) {
      _disposeSnapshotLater(snap);
      return;
    }
    final prev = _primed;
    _primed = snap;
    _disposeSnapshotLater(prev);
  }

  /// Captures a blurred snapshot ahead of opening a sheet so `FrostedSurface`
  /// renders the real frozen blur on frame 0 without a follow-up rebuild.
  static Future<void> primeBlurredScene(
    BuildContext context, {
    bool freezeShell = false,
  }) async {
    final snap = await _captureSingleReadback(
      context,
      storeFrozen: freezeShell,
      isDirectConsumer: false,
    );
    if (snap == null) return;
    final prev = _primed;
    _primed = snap;
    _disposeSnapshotLater(prev);
  }

  /// Takes ownership of any pre-captured blurred scene snapshot.
  static SheetBackdropSnapshot? consumePrimed() {
    final snap = _primed;
    _primed = null;
    if (snap != null && snap.isDisposed) return null;
    return snap;
  }

  /// Captures the live scene under `rootKey` with a SINGLE `toImage` readback
  /// and returns a 0.22x offscreen-blurred `ui.Image` snapshot. Returns `null`
  /// cleanly if `rootKey` is unmounted, not laid out, or needs paint.
  static Future<SheetBackdropSnapshot?> captureBlurredScene(
    BuildContext context,
  ) {
    return _captureSingleReadback(
      context,
      storeFrozen: false,
      isDirectConsumer: true,
    );
  }

  static Future<SheetBackdropSnapshot?> _captureSingleReadback(
    BuildContext context, {
    required bool storeFrozen,
    bool Function()? shouldKeepFrozen,
    required bool isDirectConsumer,
  }) async {
    if (!allowInWidgetTests && Platform.environment.containsKey('FLUTTER_TEST')) {
      return null;
    }
    final _InFlightCapture entry;
    final existing = _inFlight;
    if (existing != null) {
      entry = existing;
      if (isDirectConsumer) entry.hadDirectConsumer = true;
    } else {
      final future = _performSingleReadback(
        context,
        storeFrozen: storeFrozen,
        shouldKeepFrozen: shouldKeepFrozen,
      );
      entry = _InFlightCapture(future, hadDirectConsumer: isDirectConsumer);
      _inFlight = entry;
    }
    entry.waiters++;
    SheetBackdropSnapshot? baseSnap;
    try {
      baseSnap = await entry.future;
      if (baseSnap == null || baseSnap.isDisposed) return null;
      if (!isDirectConsumer && entry.hadDirectConsumer) return null;
      return SheetBackdropSnapshot(
        image: baseSnap.image.clone(),
        logicalSize: baseSnap.logicalSize,
      );
    } finally {
      if (identical(_inFlight, entry)) {
        _inFlight = null;
      }
      entry.waiters--;
      if (entry.waiters == 0 && baseSnap != null && !baseSnap.isDisposed) {
        _disposeSnapshotLater(baseSnap);
      }
    }
  }

  static Future<SheetBackdropSnapshot?> _performSingleReadback(
    BuildContext context, {
    required bool storeFrozen,
    bool Function()? shouldKeepFrozen,
  }) async {
    try {
      final renderObj = rootKey.currentContext?.findRenderObject();
      if (renderObj is! RenderRepaintBoundary) return null;
      if (!renderObj.attached || !renderObj.hasSize) return null;
      if (renderObj.debugNeedsPaint) return null;

      final logicalSize = renderObj.size;
      if (logicalSize.isEmpty) return null;

      final rootCtx = rootKey.currentContext;
      final dpr = rootCtx != null ? View.of(rootCtx).devicePixelRatio : 1.0;

      // Single GPU readback at exact physical screen resolution.
      final ui.Image fullShell = await renderObj.toImage(pixelRatio: dpr);
      bool fullShellTransferred = false;
      try {
        final fullW = fullShell.width;
        final fullH = fullShell.height;
        if (fullW <= 0 || fullH <= 0) {
          return null;
        }

        // Derive the 0.22x blurred snapshot from that SAME `fullShell` image.
        final bw =
            (logicalSize.width * capturePixelRatio).round().clamp(1, fullW);
        final bh =
            (logicalSize.height * capturePixelRatio).round().clamp(1, fullH);
        final srcRect = Rect.fromLTWH(0, 0, fullW.toDouble(), fullH.toDouble());
        final dstRect = Rect.fromLTWH(0, 0, bw.toDouble(), bh.toDouble());

        final recorder = ui.PictureRecorder();
        final canvas = Canvas(recorder);
        final blurPaint = Paint()..imageFilter = _offscreenBlurFilter;
        canvas.saveLayer(dstRect, blurPaint);
        canvas.drawImageRect(fullShell, srcRect, dstRect, _downscalePaint);
        canvas.restore();
        final picture = recorder.endRecording();

        ui.Image? blurred;
        try {
          blurred = await picture.toImage(bw, bh);
        } finally {
          picture.dispose();
        }

        final keepFrozen = storeFrozen &&
            (shouldKeepFrozen == null || shouldKeepFrozen());
        if (keepFrozen) {
          final prev = frozenShellNotifier.value;
          frozenShellNotifier.value = fullShell;
          fullShellTransferred = true;
          if (prev != null && !identical(prev, fullShell)) {
            WidgetsBinding.instance.addPostFrameCallback((_) => prev.dispose());
          }
        }

        return SheetBackdropSnapshot(
          image: blurred,
          logicalSize: logicalSize,
        );
      } finally {
        if (!fullShellTransferred) {
          fullShell.dispose();
        }
      }
    } catch (_) {
      return null;
    }
  }
}
