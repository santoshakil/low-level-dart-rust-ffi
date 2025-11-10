import 'dart:ffi';
import 'dart:io';

import 'package:path/path.dart' as path;

class LibraryLoader {
  static DynamicLibrary? _library;

  static DynamicLibrary load() {
    if (_library != null) return _library!;

    final candidates = _getLibraryCandidates();

    for (var candidate in candidates) {
      try {
        _library = DynamicLibrary.open(candidate);
        print('✅ Loaded library from: $candidate');
        return _library!;
      } catch (e) {
        continue;
      }
    }

    throw Exception('Failed to load library. Tried:\n${candidates.map((c) => '  - $c').join('\n')}');
  }

  static List<String> _getLibraryCandidates() {
    var candidates = <String>[];

    final scriptDir = path.dirname(Platform.script.toFilePath());
    final projectRoot = path.normalize(path.join(scriptDir, '..', '..'));

    final libName = _getLibraryName();

    if (Platform.environment.containsKey('RUST_LIB_PATH')) {
      candidates.add(Platform.environment['RUST_LIB_PATH']!);
    }

    candidates.addAll([
      path.join(projectRoot, 'rust', 'target', 'release', libName),
      path.join(projectRoot, 'rust', 'target', 'debug', libName),
      path.join(scriptDir, '..', '..', 'rust', 'target', 'release', libName),
      path.join(scriptDir, '..', '..', 'rust', 'target', 'debug', libName),
    ]);

    if (Platform.isLinux || Platform.isMacOS) {
      candidates.addAll(['/usr/local/lib/$libName', '/usr/lib/$libName', path.join(Directory.current.path, libName)]);
    } else if (Platform.isWindows) {
      candidates.addAll([
        path.join(Directory.current.path, libName),
        path.join(Platform.environment['USERPROFILE'] ?? '', libName),
      ]);
    }

    return candidates.where((c) => c.isNotEmpty).toList();
  }

  static String _getLibraryName() {
    if (Platform.isLinux) {
      return 'liblow_level_dart_rust.so';
    } else if (Platform.isMacOS) {
      return 'liblow_level_dart_rust.dylib';
    } else if (Platform.isWindows) {
      return 'low_level_dart_rust.dll';
    } else {
      throw UnsupportedError('Unsupported platform: ${Platform.operatingSystem}');
    }
  }

  static void printDebugInfo() {
    print('🔍 Library search paths:');
    for (var candidate in _getLibraryCandidates()) {
      final exists = File(candidate).existsSync();
      print('  ${exists ? "✅" : "❌"} $candidate');
    }
  }
}
