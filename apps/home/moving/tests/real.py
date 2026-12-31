"""Starts a Jellyfin of its own in a container, puts an invented household into it, runs tests/real.rs against it and takes everything away again.

    python3 apps/home/moving/tests/real.py [10.9.11]        needs docker, ffmpeg and about 2 GB of disk; port and name are its own

It never speaks to any other server. Internet providers are off in its libraries."""
import json, os, shutil, subprocess, sys, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, '../../../..'))
VERSION = sys.argv[1] if len(sys.argv) > 1 else 'latest'
IMAGE, NAME, DIR = f'jellyfin/jellyfin:{VERSION}', 'lectusplay-moving-test', os.path.join(REPO, '.toolchain/run/moving')
at = token = ''

def run(*a, **k): return subprocess.run(a, capture_output=True, text=True, **k)
def ask(method, path, body=None, by=None, device='setup'):
    head = f'MediaBrowser Client="t", Device="t", DeviceId="{device}", Version="1"' + (f', Token="{by or token}"' if by or token else '')
    data = json.dumps(body).encode() if body is not None else None if method == 'GET' else b''
    r = urllib.request.Request(at + path.replace(' ', '%20'), method=method, data=data, headers={'Authorization': head, 'Content-Type': 'application/json'})
    with urllib.request.urlopen(r, timeout=30) as x:
        s = x.read()
        return json.loads(s) if s[:1] in b'{["' and s else s.decode()
def until(what, seconds=120):
    for _ in range(seconds):
        try:
            r = what()
            if r: return r
        except (OSError, ValueError, KeyError): pass
        time.sleep(1)
    sys.exit('It does not get ready.')

def film(path, seconds):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'lavfi', '-i', f'testsrc=s=160x90:r=5:d={seconds}', '-f', 'lavfi', '-i', f'sine=d={seconds}', '-c:v', 'libx264', '-preset', 'ultrafast', '-c:a', 'aac', '-shortest', path], check=True)

def main():
    global at, token
    if shutil.disk_usage(REPO).free < 15 << 30: sys.exit('Less than 15 GB are free.')
    log = "The Keeper's Log"
    for n, y, s in (('Nosferatu', 1922, 600), ('Metropolis', 1927, 700), ('The General', 1926, 650)): film(f'{DIR}/media/films/{n} ({y})/{n} ({y}).mkv', s)
    for e, s in (('S01E01', 620), ('S01E02-E03', 640)): film(f'{DIR}/media/shows/{log} (2019)/Season 1/{log} {e}.mkv', s)
    with open(f'{DIR}/media/films/Metropolis (1927)/Metropolis (1927).nfo', 'w') as f:
        f.write('<movie><title>Metropolis</title><year>1927</year><uniqueid type="imdb" default="true">tt0017136</uniqueid></movie>')
    for d in ('config', 'cache'): os.makedirs(f'{DIR}/{d}')
    mine = ['-v', f'{DIR}/config:/config', '-v', f'{DIR}/cache:/cache', '-v', f'{DIR}/media:/media:ro']
    subprocess.run(['docker', 'run', '-d', '--name', NAME, '--memory', '1500m', '--cpus', '2', '-u', f'{os.getuid()}:{os.getgid()}', '-p', '127.0.0.1:0:8096', *mine, IMAGE], check=True)
    at = 'http://127.0.0.1:' + run('docker', 'port', NAME, '8096').stdout.split(':')[-1].strip()
    until(lambda: ask('GET', '/Startup/User') is not None)
    ask('POST', '/Startup/Configuration', {'UICulture': 'en-US', 'MetadataCountryCode': 'US', 'PreferredMetadataLanguage': 'en'})
    ask('POST', '/Startup/User', {'Name': 'ada', 'Password': 'lamp'})
    ask('POST', '/Startup/RemoteAccess', {'EnableRemoteAccess': True, 'EnableAutomaticPortMapping': False})
    ask('POST', '/Startup/Complete')
    a = until(lambda: ask('POST', '/Users/AuthenticateByName', {'Username': 'ada', 'Pw': 'lamp'}))
    token, ada = a['AccessToken'], a['User']['Id']
    none = [{'Type': t, 'MetadataFetchers': [], 'ImageFetchers': [], 'MetadataFetcherOrder': [], 'ImageFetcherOrder': []} for t in ('Movie', 'Series', 'Season', 'Episode')]
    for n, k in (('films', 'movies'), ('shows', 'tvshows')):
        ask('POST', f'/Library/VirtualFolders?name={n.title()}&collectionType={k}&refreshLibrary=false', {'LibraryOptions': {'EnableRealtimeMonitor': False, 'EnableInternetProviders': False, 'PathInfos': [{'Path': f'/media/{n}'}], 'TypeOptions': none}})
    ask('POST', '/Library/Refresh')
    items = lambda: ask('GET', f'/Items?userId={ada}&recursive=true&includeItemTypes=Movie,Episode,Series&fields=Path')['Items']
    # The length is only known when the file was read.
    until(lambda: len([i for i in items() if i.get('RunTimeTicks')]) >= 5 and len(items()) == 6)
    time.sleep(5)
    i = {x['Path'].rsplit('/', 1)[-1].split('.mkv')[0]: x['Id'] for x in items()}
    metropolis, nosferatu, show, one, two = i['Metropolis (1927)'], i['Nosferatu (1922)'], i[f'{log} (2019)'], i[f'{log} S01E01'], i[f'{log} S01E02-E03']
    bo, cy = (ask('POST', '/Users/New', {'Name': n, 'Password': p})['Id'] for n, p in (('bo', 'kite'), ('cy', 'reef')))
    films = next(l['ItemId'] for l in ask('GET', '/Library/VirtualFolders') if l['Name'] == 'Films')
    # This number is counted in another way in older versions.
    pg = next(r['Value'] for r in ask('GET', '/Localization/ParentalRatings') if r['Name'] == 'PG')
    ask('POST', f'/Users/{cy}/Policy', ask('GET', f'/Users/{cy}')['Policy'] | {'MaxParentalRating': pg, 'EnableAllFolders': False, 'EnabledFolders': [films], 'BlockUnratedItems': ['Movie']})
    ask('POST', f'/UserPlayedItems/{metropolis}?userId={ada}&datePlayed=2024-05-03T19:12:33.000Z')
    ask('POST', f'/UserItems/{nosferatu}/UserData?userId={ada}', {'PlaybackPositionTicks': 300 * 10**7, 'LastPlayedDate': '2024-06-01T20:00:00Z'})
    ask('POST', f'/UserPlayedItems/{one}?userId={bo}&datePlayed=2024-07-01T19:00:00Z'); ask('POST', f'/UserPlayedItems/{two}?userId={bo}')
    ask('POST', f'/UserFavoriteItems/{show}?userId={bo}'); ask('POST', f'/UserFavoriteItems/{metropolis}?userId={bo}')
    by = ask('POST', '/Users/AuthenticateByName', {'Username': 'bo', 'Pw': 'kite'}, device='bo')['AccessToken']
    ask('POST', '/Playlists', {'Name': 'For Halloween', 'Ids': [nosferatu, one], 'UserId': bo, 'MediaType': 'Video', 'IsPublic': False}, by, 'bo')
    ask('POST', '/Playlists', {'Name': 'Everybody', 'Ids': [metropolis], 'UserId': bo, 'MediaType': 'Video', 'IsPublic': True}, by, 'bo')
    ask('POST', f'/Collections?name=Silent ones&ids={metropolis},{nosferatu}')
    return subprocess.run([f'{REPO}/apps/r.sh', 'home/moving', 'env', f'MOVING_REAL={at}', f'MOVING_MEDIA={DIR}/media', 'cargo', 'test', '--test', 'real', '--', '--nocapture']).returncode

if __name__ == '__main__':
    if run('docker', 'container', 'inspect', NAME).returncode == 0: sys.exit(f'There is a container {NAME} already.')
    had = run('docker', 'image', 'inspect', IMAGE).returncode == 0
    shutil.rmtree(DIR, ignore_errors=True)
    code = 1
    try: code = main()
    except urllib.error.HTTPError as e: print(e, e.url.split('?')[0], e.read()[:300])
    finally:
        run('docker', 'rm', '-f', '-v', NAME)
        if not had: run('docker', 'image', 'rm', IMAGE)
        shutil.rmtree(DIR, ignore_errors=True)
    sys.exit(code)
