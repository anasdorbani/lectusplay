#!/bin/bash
# Runs the real Java of the TV app over the questions in <folder> and writes its answers beside them (names.out, sets/*/java.out).
# Needs an app/build made by Gradle (./gradlew testDebugUnitTest) and Gradle's cache. Changes nothing in app/.
set -e
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd); in=$(cd "$1" && pwd); jdk=$repo/.toolchain/jdk; out=$in/classes
b=$repo/app/build/intermediates; mkdir -p "$out"
src=$repo/app/src/main/java/dev/couch/browser
cache=${GRADLE_USER_HOME:-$HOME/.gradle}/caches
jars=$(find "$cache/modules-2/files-2.1" -name '*.jar' ! -name '*-sources.jar' | grep -E '/(junit|org\.hamcrest|org\.robolectric|org\.ow2\.asm|com\.google\.(guava|auto\.value|errorprone)|javax\.(inject|annotation)|com\.squareup\.(okhttp3|okio)|org\.jetbrains\.kotlin|org\.bouncycastle|com\.almworks\.sqlite4java|org\.conscrypt|com\.ibm\.icu)/' | grep -vE 'gradle-plugin|compiler|kotlin-(script|build|daemon|android|tooling|klib|reflect|util)' | sort -V | tr '\n' ':')
more=$(find "$cache" -path '*transform*' -name classes.jar 2>/dev/null | grep -E 'monitor|recyclerview|customview|core-|lifecycle|collection|core-1\.6|media3|annotation|tracing' | tr '\n' ':')
r=$(find "$b" -name R.jar | grep -i debug | tr '\n' ':')
sdk=$(ls -d "$repo"/.toolchain/sdk/platforms/android-*/android.jar | tail -1)
# The readers are compiled from the sources of today; the rest of the app is only there so that they can.
"$jdk/bin/javac" -nowarn -d "$out" -cp "$b/javac/debug/compileDebugJavaWithJavac/classes:$jars$more$r$sdk" "$src"/{Titles,From,Item,Works,HomeRows,Discover,Keep,Groups,Catalog,Sync,Ways,Http,TvDb,Snapshot,Tv,Soon}.java "$here/java/Golden.java" 2>&1 | grep -v '^Note' || true
"$jdk/bin/java" -Xmx3g -Dgolden="$in" -cp "$out:$b/javac/debug/compileDebugJavaWithJavac/classes:$jars$more$r$sdk" org.junit.runner.JUnitCore dev.couch.browser.Golden
