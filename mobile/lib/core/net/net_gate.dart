import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import '../ffi/engine.dart';
import '../native/native_bridge.dart';

class NetResult {
  const NetResult({
    required this.ok,
    this.statusCode,
    this.body,
    this.locationHeader,
    this.blockedOffline = false,
    this.error,
  });

  factory NetResult.blockedOffline() => const NetResult(
        ok: false,
        blockedOffline: true,
        error: 'Strict Offline Mode is on, so Renewpane did not go online.',
      );

  factory NetResult.blocked([String? reason]) => NetResult(
        ok: false,
        error: reason ?? 'That web address is not allowed.',
      );

  final bool ok;
  final int? statusCode;
  final String? body;
  final String? locationHeader;
  final bool blockedOffline;
  final String? error;
}

class NetGate {
  NetGate(this.engine);

  final EngineApi engine;

  static const Set<String> _allowedHosts = {
    'github.com',
    'raw.githubusercontent.com',
    'open.er-api.com',
  };

  Future<NetResult> head(Uri url, {required bool strictOffline}) =>
      _request('HEAD', url, strictOffline: strictOffline, maxBytes: 64 * 1024);

  Future<NetResult> get(
    Uri url, {
    required bool strictOffline,
    required int maxBytes,
  }) =>
      _request('GET', url, strictOffline: strictOffline, maxBytes: maxBytes);

  Future<NetResult> _request(
    String method,
    Uri url, {
    required bool strictOffline,
    required int maxBytes,
  }) async {
    if (kScreenshotSuite) return NetResult.blocked('Disabled in screenshot mode.');
    if (strictOffline) return NetResult.blockedOffline();

    final chk = await engine.netCheck(url.toString());
    if (!chk.allowed) {
      return chk.reason == 'offline'
          ? NetResult.blockedOffline()
          : NetResult.blocked();
    }

    if (url.scheme != 'https' ||
        !_allowedHosts.contains(url.host.toLowerCase()) ||
        url.hasPort ||
        url.userInfo.isNotEmpty) {
      return NetResult.blocked();
    }

    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 10)
      ..findProxy = HttpClient.findProxyFromEnvironment;

    try {
      return await () async {
        final req = method == 'HEAD'
            ? await client.headUrl(url)
            : await client.getUrl(url);
        req.followRedirects = false;
        req.headers.set(HttpHeaders.userAgentHeader, 'Renewpane-Android/2.0.2');
        final resp = await req.close();

        final location = resp.headers.value(HttpHeaders.locationHeader);
        if (method == 'HEAD') {
          await resp.drain<void>();
          return NetResult(
            ok: true,
            statusCode: resp.statusCode,
            locationHeader: location,
          );
        }

        final builder = BytesBuilder(copy: false);
        await for (final chunk in resp) {
          if (builder.length + chunk.length > maxBytes) {
            return const NetResult(
              ok: false,
              error: 'The download was larger than expected.',
            );
          }
          builder.add(chunk);
        }

        return NetResult(
          ok: resp.statusCode >= 200 && resp.statusCode < 300,
          statusCode: resp.statusCode,
          body: utf8.decode(builder.takeBytes(), allowMalformed: false),
          locationHeader: location,
        );
      }()
          .timeout(const Duration(seconds: 30));
    } catch (_) {
      return const NetResult(
        ok: false,
        error: 'Could not reach the server. Please try again later.',
      );
    } finally {
      client.close(force: true);
    }
  }
}
