#!/bin/sh
# Starts a TV-sized Android emulator with no window. Run it from a fresh SSH login, so the kvm group applies.
cd "$(dirname "$0")" || exit 1
[ -w /dev/kvm ] || { echo "This login can't use KVM yet. Open a new SSH connection and try again."; exit 1; }
export ANDROID_SDK_ROOT=$PWD/.toolchain/sdk ANDROID_AVD_HOME=$PWD/.toolchain/avd
nohup .toolchain/sdk/emulator/emulator -avd tv -no-window -no-audio -no-boot-anim -gpu swiftshader_indirect > build-emulator.log 2>&1 &
echo "Emulator starting (process $!). You can close this window."
