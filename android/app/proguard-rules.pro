# The native library calls these by their names.
-keep class io.github.umutkocak.copyard.core.Native { *; }
-keep interface io.github.umutkocak.copyard.core.Listener { *; }
-keep class * implements io.github.umutkocak.copyard.core.Listener { *; }
-dontwarn javax.annotation.**
