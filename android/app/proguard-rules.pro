# Keep OkHttp / Okio
-dontwarn okhttp3.**
-dontwarn okio.**
-dontwarn javax.annotation.**
-dontwarn org.codehaus.mojo.animal_sniffer.**

# Keep AndroidViewModel constructors used via reflection by ViewModelProvider
-keepclassmembers class * extends androidx.lifecycle.AndroidViewModel {
    public <init>(android.app.Application);
}
-keepclassmembers class * extends androidx.lifecycle.ViewModel {
    public <init>();
}

# Keep Application, Services, Activities, FileProvider instantiation
-keep class com.senkron.app.SenkronApplication { <init>(); }
-keep class com.senkron.app.MainActivity { <init>(); }
-keep class com.senkron.app.ClipboardShareActivity { <init>(); }
-keep class com.senkron.app.sync.SenkronForegroundService { <init>(); }
-keep class com.senkron.app.sync.SenkronClipboardAccessibilityService { <init>(); }
-keep class androidx.core.content.FileProvider { *; }

# Keep Kotlin Coroutines internal classes
-keepnames class kotlinx.coroutines.internal.MainDispatcherFactory {}
-keepnames class kotlinx.coroutines.CoroutineExceptionHandler {}
-keepclassmembers class kotlinx.coroutines.** {
    volatile <fields>;
}

# Strip verbose/debug/info logs safely in release
-assumenosideeffects class android.util.Log {
    public static boolean isLoggable(java.lang.String, int);
    public static int v(...);
    public static int i(...);
    public static int d(...);
}
