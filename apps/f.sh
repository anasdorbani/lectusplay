#!/bin/bash
# flutter with this project's own tools and package folder, run from the folder you are in. Usage: ../f.sh test
T=$(cd "$(dirname "$0")/../.toolchain" && pwd)
export PUB_CACHE=$T/pub ANDROID_HOME=$T/sdk JAVA_HOME=$T/jdk FLUTTER_SUPPRESS_ANALYTICS=true CI=true PATH=$T/flutter/bin:$T/jdk/bin:$PATH
exec flutter "$@"
