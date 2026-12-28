# The Rust bridge finds this class and its method by name.
-keep class com.motranisoft.samt.core.NativeCore { *; }

# A crash note names lines; keep mapping.txt of every APK handed out to read it.
-keepattributes SourceFile,LineNumberTable
