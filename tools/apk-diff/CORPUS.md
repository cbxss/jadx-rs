jadx-rs real-APK corpus
=======================

All APKs are open-source apps from F-Droid. They are untrusted data: only
decompile them, never install or execute them.

Java reference outputs live in ../ref/<name>/ (log in ../ref/<name>.log),
generated with the pinned Java jadx CLI, single-threaded to avoid
scheduling-dependent output:

  jadx-java-ref/bin/jadx -j 1 -d ref/<name> apks/<name>.apk > ref/<name>.log 2>&1

Not included here (covered elsewhere, see /home/cbass/Code/oreo/apk):
oreo-a11y.apk, AuroraStore-4.8.1.apk.

name                     | source URL                                                              | why
-------------------------+-------------------------------------------------------------------------+-----------------------------------------------
connectbot-1.8.7-2015    | https://f-droid.org/repo/org.connectbot_377.apk                         | Very old (2015) pure-Java app, dx-compiled (dex 035, no D8/R8 marker), unobfuscated; small sanity baseline for legacy dx bytecode patterns.
k9mail-5.208-2017        | https://f-droid.org/repo/com.fsck.k9_23271.apk                          | Old (2017) large Java-only mail client built with dx (no D8 marker); big switch/try-catch heavy methods, pre-desugaring anonymous classes.
opencamera-1.56.2        | https://f-droid.org/repo/net.sourceforge.opencamera_96.apk              | Modern Java-only app compiled with D8 but NOT minified/obfuscated; very large methods (camera controller), original names.
shatteredpd-4.0.2        | https://f-droid.org/repo/com.shatteredpixel.shatteredpixeldungeon_922.apk | Game (libGDX, Java): lots of math, big methods, many small classes; R8 full mode; native libs (gdx) for 4 ABIs.
libretube-32.1           | https://f-droid.org/repo/com.github.libretube_72.apk                    | R8-obfuscated (full mode) Kotlin app, multidex (3), dex 038, core library desugaring (desugar_jdk_libs nio); coroutines/flows.
newpipe-0.29.1           | https://f-droid.org/repo/org.schabi.newpipe_1015.apk                    | Java 8+ lambda/desugaring heavy (RxJava, streams), R8 full mode with desugar_jdk_libs, multidex (3), mixed Java/Kotlin + some Compose.
seal-1.13.1              | https://f-droid.org/repo/com.junkfood.seal_11314.apk                    | Jetpack Compose (Kotlin) app, R8 full mode (includes cf-backend R8 marker); native libs (python/ffmpeg) for x86_64 and large assets.
connectbot-1.11.1        | https://f-droid.org/repo/org.connectbot_11101000.apk                    | Modern rewrite of the same app as the 2015 entry (Kotlin + Compose, R8 9.x, dex 037), lots of native libs; old/new bytecode of one codebase.
antennapod-3.12.3        | https://f-droid.org/repo/de.danoeh.antennapod_3120395.apk               | Large mostly-Java app (some Kotlin), R8 full mode, multidex (3), RxJava/lambdas; native libs.
vlc-3.7.2                | https://f-droid.org/repo/org.videolan.vlc_13070208.apk                  | Big app with native libs (libvlc, x86_64) and big resources; 6 dex files (~40 MB of dex), D8 with core library desugaring, mixed Java/Kotlin, min-api 17.

No Scala/Groovy/Clojure-compiled app could be found in the F-Droid repo or
archive (the Scala-built Antox client is no longer published), so the
non-javac/kotlinc bytecode category is not covered.

Timings (Java jadx -j 1 wall time) are recorded in ref/TIMINGS.

Note: connectbot-1.11.1 took ~890 s in Java jadx (just under the 15 min cap);
progress stalled for ~13 min at 1594/3325 classes on one pathological class
(machine was also heavily loaded at the time). All other APKs finish in
3-60 s. Expect jadx-rs to need a long timeout (or a hang check) on it.
