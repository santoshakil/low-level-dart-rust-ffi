import 'dart:ffi';
import 'library_loader.dart';

typedef InitLibraryFunc = Void Function();
typedef InitLibraryDart = void Function();

class FFIBridge {
  static FFIBridge? _instance;
  final DynamicLibrary _lib;

  late final InitLibraryDart initLibrary;

  FFIBridge._(this._lib) {
    _bindFunctions();
    initLibrary();
  }

  factory FFIBridge.load() {
    if (_instance != null) return _instance!;

    final lib = LibraryLoader.load();
    _instance = FFIBridge._(lib);
    return _instance!;
  }

  void _bindFunctions() {
    initLibrary = _lib.lookupFunction<InitLibraryFunc, InitLibraryDart>('init_library');
  }

  DynamicLibrary get library => _lib;
}
