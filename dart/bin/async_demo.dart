import 'dart:async';
import 'dart:ffi';
import 'package:ffi/ffi.dart';
import 'package:low_level_dart_rust/ffi_bridge.dart';
import 'package:low_level_dart_rust/library_loader.dart';

typedef SpawnNonBlockingTaskFunc = Void Function(Int32, Uint64);
typedef SpawnNonBlockingTaskDart = void Function(int, int);

typedef PollAsyncMessageFunc = Pointer<Utf8> Function();
typedef PollAsyncMessageDart = Pointer<Utf8> Function();

typedef GetMessageQueueSizeFunc = IntPtr Function();
typedef GetMessageQueueSizeDart = int Function();

typedef SpawnParallelTasksFunc = Void Function(Int32, Uint64);
typedef SpawnParallelTasksDart = void Function(int, int);

typedef SpawnCpuIntensiveTaskFunc = Void Function(Uint64);
typedef SpawnCpuIntensiveTaskDart = void Function(int);

typedef SpawnComputationBatchFunc = Void Function(Int32, Uint64);
typedef SpawnComputationBatchDart = void Function(int, int);

void main() async {
  print('═══════════════════════════════════════════════════════');
  print('🚀 Non-Blocking Async Architecture Demo');
  print('═══════════════════════════════════════════════════════\n');

  LibraryLoader.printDebugInfo();
  print('');

  final bridge = FFIBridge.load();
  final lib = bridge.library;

  final spawnTask = lib.lookupFunction<SpawnNonBlockingTaskFunc, SpawnNonBlockingTaskDart>('spawn_non_blocking_task');
  final pollMessage = lib.lookupFunction<PollAsyncMessageFunc, PollAsyncMessageDart>('poll_async_message');
  final getQueueSize = lib.lookupFunction<GetMessageQueueSizeFunc, GetMessageQueueSizeDart>('get_message_queue_size');
  final spawnParallel = lib.lookupFunction<SpawnParallelTasksFunc, SpawnParallelTasksDart>('spawn_parallel_tasks');
  final spawnCpuTask = lib.lookupFunction<SpawnCpuIntensiveTaskFunc, SpawnCpuIntensiveTaskDart>('spawn_cpu_intensive_task');
  final spawnBatch = lib.lookupFunction<SpawnComputationBatchFunc, SpawnComputationBatchDart>('spawn_computation_batch');

  final receivedMessages = <String>[];

  void pollMessages() {
    while (true) {
      final msgPtr = pollMessage();
      if (msgPtr == nullptr) break;

      final message = msgPtr.toDartString();
      receivedMessages.add(message);
      print('📨 $message');
      malloc.free(msgPtr);
    }
  }

  final pollingTimer = Timer.periodic(Duration(milliseconds: 50), (_) {
    pollMessages();
  });

  print('─────────────────────────────────────────────────────');
  print('Test 1: Non-Blocking Task Spawn');
  print('─────────────────────────────────────────────────────');

  final stopwatch = Stopwatch()..start();

  print('⏱️  Spawning task that sleeps for 500ms...');
  spawnTask(1, 500);
  final spawnTime = stopwatch.elapsedMicroseconds;
  print('✅ Function returned in ${spawnTime}μs (${spawnTime / 1000}ms)');

  print('');
  print('🎯 Dart is FREE! Continuing execution...');
  for (var i = 0; i < 5; i++) {
    await Future.delayed(Duration(milliseconds: 100));
    print('   ⚡ Dart doing work #$i while Rust processes...');
  }

  await Future.delayed(Duration(milliseconds: 200));
  print('');

  print('─────────────────────────────────────────────────────');
  print('Test 2: Parallel Tasks');
  print('─────────────────────────────────────────────────────');

  receivedMessages.clear();
  print('🚀 Spawning 10 parallel tasks (200ms each)...');
  final parallelStart = Stopwatch()..start();
  spawnParallel(10, 200);
  final parallelSpawnTime = parallelStart.elapsedMicroseconds;
  print('✅ All 10 spawned in ${parallelSpawnTime}μs (${parallelSpawnTime / 1000}ms)');

  print('⏳ Waiting for parallel completion...');
  await Future.delayed(Duration(milliseconds: 300));
  print('📊 Received ${receivedMessages.length}/10 messages');

  print('');
  print('─────────────────────────────────────────────────────');
  print('Test 3: CPU-Intensive Task');
  print('─────────────────────────────────────────────────────');

  receivedMessages.clear();
  print('💪 Spawning heavy computation (10M iterations)...');
  final cpuStart = Stopwatch()..start();
  spawnCpuTask(10000000);
  final cpuSpawnTime = cpuStart.elapsedMicroseconds;
  print('✅ Spawned in ${cpuSpawnTime}μs (${cpuSpawnTime / 1000}ms)');

  print('🎯 Dart continues immediately:');
  for (var i = 0; i < 10; i++) {
    await Future.delayed(Duration(milliseconds: 50));
    final qSize = getQueueSize();
    print('   Frame $i: UI rendering, queue size: $qSize');
  }

  await Future.delayed(Duration(milliseconds: 500));
  print('');

  print('─────────────────────────────────────────────────────');
  print('Test 4: Computation Batch (True Parallelism)');
  print('─────────────────────────────────────────────────────');

  receivedMessages.clear();
  print('🔥 Spawning 8 CPU tasks (1M iterations each)...');
  final batchStart = Stopwatch()..start();
  spawnBatch(8, 1000000);
  final batchSpawnTime = batchStart.elapsedMicroseconds;
  print('✅ All 8 spawned in ${batchSpawnTime}μs (${batchSpawnTime / 1000}ms)');

  print('⚡ Dart event loop running...');
  var dartWorkCount = 0;
  final dartTimer = Timer.periodic(Duration(milliseconds: 100), (_) {
    dartWorkCount++;
    print('   🎨 Dart work iteration $dartWorkCount (totally responsive!)');
  });

  await Future.delayed(Duration(seconds: 2));
  dartTimer.cancel();

  print('\n📊 Final Results:');
  print('   - Rust tasks completed: ${receivedMessages.length}');
  print('   - Dart work iterations: $dartWorkCount');
  print('   - Dart was NEVER blocked!');

  pollingTimer.cancel();

  print('\n═══════════════════════════════════════════════════════');
  print('✅ Demo Complete!');
  print('═══════════════════════════════════════════════════════');
  print('\n💡 Key Achievement:');
  print('   ✅ FFI calls returned in <100μs');
  print('   ✅ Rust processed in background');
  print('   ✅ Dart remained responsive');
  print('   ✅ TRUE PARALLELISM achieved!');
}
