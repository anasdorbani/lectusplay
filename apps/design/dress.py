"""Puts LectusPlay's name, icon and first picture into the five platform folders. Run again after `flutter create`. CHROME=... python dress.py"""
import re,os,io,json,pathlib,plistlib
from PIL import Image
from playwright.sync_api import sync_playwright
P=pathlib.Path(__file__).resolve().parents[2]; A=P/'apps/lectusplay'
W=re.findall(r' d="([^"]*)"',(P/'design/brand/lectusplay-logo-dark.svg').read_text())
sofa=f'<path fill="#fff" fill-rule="evenodd" d="{W[0]}"/><path fill="#fff" d="{W[1]}"/>'
SOFA=.70     # how much of the square the sofa is wide, on every platform: it reaches Apple's outer circle, and stays inside the 66 of 108 dp that Android never cuts
def svg(s,part,r=0,inset=0,back='#6D28D9'):
    q=s-2*inset; w=q*part*120/104; h=w*.8     # the drawing is 120 by 96, the sofa in it 104 by 72 around (60, 50)
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}"><rect x="{inset}" y="{inset}" width="{q}" height="{q}" rx="{r*q}" fill="{back}"/><svg x="{(s-w)/2}" y="{(s-h)/2-w/60}" width="{w}" height="{h}" viewBox="0 0 120 96">{sofa}</svg></svg>'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path=os.environ['CHROME']); g=b.new_page(viewport=dict(width=1024,height=1024))
    def shot(s): g.set_content(f'<style>body{{margin:0}}</style>{s}'); return Image.open(io.BytesIO(g.screenshot(omit_background=True)))
    full=shot(svg(1024,SOFA)).convert('RGB'); mac=shot(svg(1024,SOFA,.225,100)); win=shot(svg(1024,SOFA,.2)); launch=shot(svg(1024,.78,back='none'))
for d in ('ios','macos'):
    for f in (A/d/'Runner/Assets.xcassets/AppIcon.appiconset').glob('*.png'):
        n=Image.open(f).size; (full if d=='ios' else mac).resize(n,Image.LANCZOS).save(f)
for f in (A/'ios/Runner/Assets.xcassets/LaunchImage.imageset').glob('*.png'):
    k=3 if '3x' in f.name else 2 if '2x' in f.name else 1; launch.resize((140*k,140*k),Image.LANCZOS).save(f)
win.save(A/'windows/runner/resources/app_icon.ico',sizes=[(x,x) for x in (16,24,32,48,64,128,256)])
R=A/'android/app/src/main/res'
for n,s in dict(mdpi=48,hdpi=72,xhdpi=96,xxhdpi=144,xxxhdpi=192).items(): win.resize((s,s),Image.LANCZOS).save(R/f'mipmap-{n}/ic_launcher.png')
v=lambda c,size,k: f'<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="{size}dp" android:height="{size}dp" android:viewportWidth="108" android:viewportHeight="108">\n    <group android:translateX="{54-60*k:g}" android:translateY="{54-50*k:g}" android:scaleX="{k}" android:scaleY="{k}">\n        <path android:fillColor="{c}" android:fillType="evenOdd" android:pathData="{W[0]}" />\n        <path android:fillColor="{c}" android:pathData="{W[1]}" />\n    </group>\n</vector>\n'
(R/'drawable').mkdir(exist_ok=True); (R/'drawable/sofa.xml').write_text(v('#FFFFFFFF',108,round(72*SOFA/104,4)))
(R/'mipmap-anydpi-v26').mkdir(exist_ok=True)
(R/'mipmap-anydpi-v26/ic_launcher.xml').write_text('<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n    <background android:drawable="@color/tile" />\n    <foreground android:drawable="@drawable/sofa" />\n    <monochrome android:drawable="@drawable/sofa" />\n</adaptive-icon>\n')
(R/'values/colors.xml').write_text('<resources>\n    <color name="tile">#6D28D9</color>\n</resources>\n')
for d in ('drawable','drawable-v21'): (R/d/'launch_background.xml').write_text('<layer-list xmlns:android="http://schemas.android.com/apk/res/android">\n    <item android:drawable="@color/tile" />\n    <item android:gravity="center" android:width="216dp" android:height="216dp" android:drawable="@drawable/sofa" />\n</layer-list>\n')
style=lambda extra='': '<resources>\n    <style name="LaunchTheme" parent="@android:style/Theme.Black.NoTitleBar">\n        <item name="android:windowBackground">@drawable/launch_background</item>\n        <item name="android:statusBarColor">#00000000</item>\n        <item name="android:navigationBarColor">#00000000</item>\n'+extra+'    </style>\n    <style name="NormalTheme" parent="@android:style/Theme.Black.NoTitleBar">\n        <item name="android:windowBackground">@android:color/black</item>\n    </style>\n</resources>\n'
(R/'values/styles.xml').write_text(style()); (R/'values-night/styles.xml').unlink(missing_ok=True)
(R/'values-v31').mkdir(exist_ok=True); (R/'values-v31/styles.xml').write_text(style('        <item name="android:windowSplashScreenBackground">@color/tile</item>\n        <item name="android:windowSplashScreenAnimatedIcon">@drawable/sofa</item>\n'))
def plist(f,d): 
    x=plistlib.loads(f.read_bytes()); new={k:v for k,v in d.items() if k not in x or k.startswith("CFBundle")}      # what somebody wrote there later stays
    if any(x.get(k)!=v for k,v in new.items()): x.update(new); f.write_bytes(plistlib.dumps(x,sort_keys=False))
web={'NSAllowsArbitraryLoads':True,'NSAllowsLocalNetworking':True}     # most TV services have no secure address
plist(A/'ios/Runner/Info.plist',dict(CFBundleDisplayName='LectusPlay',CFBundleName='LectusPlay',NSAppTransportSecurity=web,NSLocalNetworkUsageDescription='LectusPlay uses your Wi-Fi to be the remote of your TV.',UIBackgroundModes=['audio'],UIStatusBarStyle='UIStatusBarStyleLightContent',UIUserInterfaceStyle='Dark',ITSAppUsesNonExemptEncryption=False))
plist(A/'macos/Runner/Info.plist',dict(CFBundleDisplayName='LectusPlay',NSAppTransportSecurity=web,NSLocalNetworkUsageDescription='LectusPlay uses your Wi-Fi to be the remote of your TV.'))
for f in ('DebugProfile','Release'): plist(A/f'macos/Runner/{f}.entitlements',{'com.apple.security.network.client':True})
def sub(f,*r):
    f=A/f; s=f.read_text()
    for a,b in r: s=re.sub(a,b,s)
    f.write_text(s)
sub('ios/Runner/Base.lproj/LaunchScreen.storyboard',(r'<color key="backgroundColor"[^>]*/>','<color key="backgroundColor" red="0.427" green="0.157" blue="0.851" alpha="1" colorSpace="custom" customColorSpace="sRGB"/>'))
sub('macos/Runner/Configs/AppInfo.xcconfig',(r'PRODUCT_NAME = .*','PRODUCT_NAME = LectusPlay'),(r'PRODUCT_COPYRIGHT = .*','PRODUCT_COPYRIGHT = MIT licence'))
sub('windows/runner/main.cpp',(r'L"lectusplay"','L"LectusPlay"'),(r'size\(1280, 720\)','size(1280, 800)'))
sub('windows/runner/Runner.rc',(r'"FileDescription", "[^"]*"','"FileDescription", "LectusPlay"'),(r'"ProductName", "[^"]*"','"ProductName", "LectusPlay"'),(r'"LegalCopyright", "[^"]*"','"LegalCopyright", "MIT licence"'),(r'"CompanyName", "[^"]*"','"CompanyName", "LectusPlay"'))
sub('linux/runner/my_application.cc',(r'"lectusplay"\);','"LectusPlay");'),(r'1280, 720\)','1280, 800)'))
sub('android/app/src/main/AndroidManifest.xml',(r'android:label="lectusplay"','android:label="LectusPlay"'),(r'(<manifest[^>]*>\n)(?!    <uses)',r'\1    <uses-permission android:name="android.permission.INTERNET" />\n    <uses-permission android:name="android.permission.WAKE_LOCK" />\n'),(r'(android:icon="@mipmap/ic_launcher")(?!\n        android:uses)',r'\1\n        android:usesCleartextTraffic="true"\n        android:allowBackup="false"'),(r'(android:hardwareAccelerated="true")(?!\n            android:supports)',r'\1\n            android:supportsPictureInPicture="true"\n            android:resizeableActivity="true"'))
(A/'build').mkdir(exist_ok=True); full.resize((256,256)).save(A/'build/icon-ios.png'); mac.resize((256,256)).save(A/'build/icon-mac.png'); win.resize((256,256)).save(A/'build/icon-win.png')
print('dressed')
