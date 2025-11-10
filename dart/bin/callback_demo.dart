import 'dart:ffi';

import 'package:low_level_dart_rust/ffi_bridge.dart';
import 'package:low_level_dart_rust/library_loader.dart';

typedef DartCallback = Void Function(Int32);
typedef RegisterDartCallbackFunc = Void Function(Pointer<NativeFunction<DartCallback>>);
typedef RegisterDartCallbackDart = void Function(Pointer<NativeFunction<DartCallback>>);

typedef TriggerCallbackFunc = Void Function(Int32);
typedef TriggerCallbackDart = void Function(int);

typedef TriggerMultipleCallbacksFunc = Void Function(Int32, Int32);
typedef TriggerMultipleCallbacksDart = void Function(int, int);

void _dartCallback(int value) {
  print('📞 Dart callback received: $value');
}

void main() {
  print('═══════════════════════════════════════════════════════');
  print('🎯 Callback Demo');
  print('═══════════════════════════════════════════════════════\n');

  LibraryLoader.printDebugInfo();
  print('');

  final bridge = FFIBridge.load();
  final lib = bridge.library;

  final registerCallback = lib.lookupFunction<RegisterDartCallbackFunc, RegisterDartCallbackDart>(
    'register_dart_callback',
  );
  final triggerCallback = lib.lookupFunction<TriggerCallbackFunc, TriggerCallbackDart>('trigger_callback');
  final triggerMultipleCallbacks = lib.lookupFunction<TriggerMultipleCallbacksFunc, TriggerMultipleCallbacksDart>(
    'trigger_multiple_callbacks',
  );

  print('─────────────────────────────────────────────────────');
  print('Test 1: Register and Trigger Callback');
  print('─────────────────────────────────────────────────────');

  final callbackPointer = Pointer.fromFunction<DartCallback>(_dartCallback);
  print('🔗 Registering Dart callback with Rust...');
  registerCallback(callbackPointer);

  print('🚀 Triggering callback with value 42...');
  triggerCallback(42);

  print('');
  print('─────────────────────────────────────────────────────');
  print('Test 2: Multiple Callbacks');
  print('─────────────────────────────────────────────────────');

  print('🚀 Triggering 5 callbacks starting from 100...');
  triggerMultipleCallbacks(100, 5);

  print('');
  print('═══════════════════════════════════════════════════════');
  print('✅ Callback Demo Complete!');
  print('═══════════════════════════════════════════════════════');
  print('\n💡 Key Achievement:');
  print('   ✅ Rust can call Dart functions via FFI');
  print('   ✅ Single callback registered and triggered multiple times');
  print('   ✅ Zero-overhead function pointer passing');
}
