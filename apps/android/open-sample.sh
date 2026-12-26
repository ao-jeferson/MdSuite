#!/bin/sh
# Open the sample document in a running emulator, and check that it is shown.
set -eu

cd "$(dirname "$0")/../.."
app=io.github.ao_jeferson.mdsuite
mkdir -p screenshots

# Save the screen, with a small copy in the log to look at without a download.
screenshot() {
    adb exec-out screencap -p > "screenshots/$1.png"
    echo "$1 data:image/jpeg;base64,$(convert "screenshots/$1.png" -resize 420x -quality 70 jpg:- | base64 -w 0)"
}

adb install -r apps/android/app/build/outputs/apk/debug/app-debug.apk
adb push apps/apple/sample.md /sdcard/Download/sample.md
adb shell content call --method scan_volume --uri content://media --arg external_primary > /dev/null
id=$(adb shell "content query --uri content://media/external/file --projection _id --where \"_display_name='sample.md'\"" |
    sed -n 's/.*_id=\([0-9]*\).*/\1/p' | head -n 1)
adb logcat -c
# The shell may read the file, and lets the app read it.
adb shell am start -W -a android.intent.action.VIEW -t text/markdown \
    -d "content://media/external/file/$id" --grant-read-uri-permission -n "$app/.MainActivity"
sleep 8
screenshot light
adb shell uiautomator dump /sdcard/window.xml > /dev/null
adb exec-out cat /sdcard/window.xml > screenshots/window.xml
adb shell input swipe 500 1500 500 200 200
sleep 2
screenshot light-2
adb shell cmd uimode night yes
sleep 4
screenshot dark
adb logcat -d -s AndroidRuntime:E > screenshots/log.txt
cat screenshots/log.txt
! grep -q "FATAL EXCEPTION" screenshots/log.txt
grep -q "Leitor do MdSuite" screenshots/window.xml
