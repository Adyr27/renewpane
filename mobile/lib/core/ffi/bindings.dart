import 'dart:ffi';
import 'dart:io';
import 'package:ffi/ffi.dart';

typedef CallNative = Pointer<Utf8> Function(
  Pointer<Uint8> methodPtr,
  IntPtr methodLen,
  Pointer<Uint8> reqPtr,
  IntPtr reqLen,
);
typedef CallDart = Pointer<Utf8> Function(
  Pointer<Uint8> methodPtr,
  int methodLen,
  Pointer<Uint8> reqPtr,
  int reqLen,
);

typedef AbiVersionNative = Pointer<Utf8> Function();
typedef AbiVersionDart = Pointer<Utf8> Function();

typedef FreeStringNative = Void Function(Pointer<Utf8> ptr);
typedef FreeStringDart = void Function(Pointer<Utf8> ptr);

class RenewpaneBindings {
  RenewpaneBindings._(this.library)
      : call = library.lookupFunction<CallNative, CallDart>('renewpane_call'),
        abiVersion = library
            .lookupFunction<AbiVersionNative, AbiVersionDart>(
                'renewpane_abi_version'),
        freeString = library
            .lookupFunction<FreeStringNative, FreeStringDart>(
                'renewpane_free_string');

  factory RenewpaneBindings.open() {
    final DynamicLibrary lib;
    if (Platform.isAndroid) {
      lib = DynamicLibrary.open('librenewpane_ffi.so');
    } else {
      final envPath = Platform.environment['RENEWPANE_FFI_PATH'];
      final path = (envPath != null && envPath.isNotEmpty)
          ? envPath
          : (File('../target/debug/renewpane_ffi.dll').existsSync()
              ? '../target/debug/renewpane_ffi.dll'
              : 'renewpane_ffi.dll');
      lib = DynamicLibrary.open(path);
    }
    return RenewpaneBindings._(lib);
  }

  final DynamicLibrary library;
  final CallDart call;
  final AbiVersionDart abiVersion;
  final FreeStringDart freeString;
}
