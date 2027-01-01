import json, os, subprocess, urllib.request, urllib.error
flat = os.getenv('TEST_FLATPAK')
cmd = ['flatpak', 'run', '--env=QUENDUDOCK_HEADLESS=1', 'com.quenduhub.QuenduDock'] if flat else ['QuenduDock.app/Contents/MacOS/quendudock']
os.environ['QUENDUDOCK_HEADLESS']='1'
with subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True) as p:
    try:
        origin, key = p.stdout.readline().strip().split('Open ')[1].split('/#')
        assert b'QuenduDock' in urllib.request.urlopen(origin).read()
        def post(path, token=key):
            req = urllib.request.Request(origin+'/'+path, data=b'{}', headers={'Origin': origin, 'X-Session':token})
            return json.load(urllib.request.urlopen(req,timeout=10))
        try:
            post('status','wrong')
            raise AssertionError('session validation')
        except urllib.error.HTTPError as e:
            assert e.code == 403
        s=post('status')
        print(s)
        if flat: assert not s['Missing']
        post('quit')
        assert p.wait(timeout=10)==0
    finally:
        if p.poll() is None: p.kill()
