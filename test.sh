#!/bin/sh
# Runs side by side: the app's screens (pictures land in app/build/sim), Android's check for calls an older Fire TV lacks, and web page navigation.
cd "$(dirname "$0")" || exit 1
python3 tests/fake_tv.py > /dev/null 2>&1 & f=$!            # the pretend TV service; stops by itself if one is already running
sleep 1
JAVA_HOME=$PWD/.toolchain/jdk .toolchain/gradle-8.9/bin/gradle -q --continue testDebugUnitTest lintDebug > build-screens.log 2>&1 & a=$!
${PYTHON:-python3} tests/nav_test.py > build-pages.log 2>&1 & b=$!
wait $a; ra=$?; wait $b; rb=$?
kill $f 2>/dev/null
python3 - <<'P'
import glob, xml.etree.ElementTree as E
for f in glob.glob('app/build/test-results/testDebugUnitTest/*.xml'):
    for c in E.parse(f).getroot().iter('testcase'):
        x = c.find('failure')
        print('ok  ' if x is None else 'FAIL', 'screens:', c.get('name'))
        if x is not None: print('   ', '\n    '.join([x.text.split('\n')[0]] + [l.strip() for l in x.text.split('\n') if 'SimulatorTest.java' in l][:3]))
P
grep -h 'error:' build-screens.log
grep -h ': Error:' app/build/lint.txt 2>/dev/null
grep -hE 'FAIL|failures|Error' build-pages.log
[ $ra = 0 ] && [ $rb = 0 ] && echo "ALL PASSED" || { echo "SOMETHING FAILED"; exit 1; }
