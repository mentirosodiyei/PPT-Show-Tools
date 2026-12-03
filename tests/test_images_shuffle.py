"""Images to PowerPoint, "Random order": the pictures are shuffled, every one
still goes in byte for byte, and the same seed gives the same order on macOS
and Windows."""
import hashlib, json, shutil, tempfile, unittest, zipfile
from pathlib import Path
from test_adaptive_resize import png
from test_images import run, slides, split_mix

NAMES = ['img1.png', 'img2.png', 'img3.png', 'img4.png', 'img5.png', 'img6.png', 'img7.png', 'img10.png']

def expected(seed, items):
    """Same Fisher–Yates as both engines."""
    out, rnd = list(items), split_mix(seed ^ 0x53485546464C4521)
    for i in range(len(out) - 1, 0, -1):
        j = next(rnd) % (i + 1); out[i], out[j] = out[j], out[i]
    return out

class RandomOrder(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp()); self.folder = self.dir / 'Trip'; self.folder.mkdir()
        for k, name in enumerate(NAMES):
            (self.folder / name).write_bytes(png(20 + k, 30))
        (self.folder / 'broken.jpg').write_bytes(b'not a picture')

    def tearDown(self):
        shutil.rmtree(self.dir, ignore_errors=True)

    def make(self, *args, name='out.pptx', **env):
        out = self.dir / name
        r = run('--images-to-ppt', *args, out, self.folder, **env)
        self.assertEqual(r.returncode, 0, r.stderr)
        return out, json.loads(r.stdout)

    def order(self, out):
        return [p[0] for pics, _ in slides(out) for p in pics]

    def test_shuffled_order_follows_the_seed_on_every_engine(self):
        out, report = self.make('--order', 'random', PPTSHOWTOOLS_RANDOM_SEED='7')
        got = self.order(out)
        self.assertEqual(got, expected(7, NAMES))
        self.assertNotEqual(got, NAMES)
        self.assertEqual(sorted(got), sorted(NAMES))
        self.assertIn('8 pictures on 8 slides, in random order', report['checks'])
        self.assertIn('random order', report['operation'])
        self.assertIn('Skipped (unreadable): broken.jpg.', report['limitations'])
        with zipfile.ZipFile(out) as z:
            media = {hashlib.sha256(z.read(n)).hexdigest() for n in z.namelist() if n.startswith('ppt/media/') and not n.endswith('/')}
        self.assertEqual(media, {hashlib.sha256((self.folder / n).read_bytes()).hexdigest() for n in NAMES})

    def test_each_run_can_give_a_different_order(self):
        orders = {tuple(self.order(self.make('--order', 'random', name=f'o{s}.pptx', PPTSHOWTOOLS_RANDOM_SEED=str(s))[0])) for s in range(1, 6)}
        self.assertGreater(len(orders), 1)
        # Without a seed the clock is used: still every picture, once.
        out, _ = self.make('--order', 'random', name='clock.pptx')
        self.assertEqual(sorted(self.order(out)), sorted(NAMES))

    def test_shuffle_with_several_per_slide(self):
        out, report = self.make('--order', 'random', '--layout', 'random', PPTSHOWTOOLS_RANDOM_SEED='42')
        counts, left, rnd = [], len(NAMES), split_mix(42)
        while left:
            n = 1 + next(rnd) % min(4, left); counts.append(n); left -= n
        self.assertEqual([len(p) for p, _ in slides(out)], counts)
        self.assertEqual(self.order(out), expected(42, NAMES))

    def test_order_shown_is_the_default(self):
        out, report = self.make('--order', 'shown', PPTSHOWTOOLS_RANDOM_SEED='7')
        self.assertEqual(self.order(out), NAMES)
        self.assertIn('8 pictures on 8 slides, in order', report['checks'])
        self.assertNotIn('random order', report['operation'])

    def test_unknown_order_is_refused(self):
        r = run('--images-to-ppt', '--order', 'backwards', self.dir / 'bad.pptx', self.folder)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn('--order must be shown or random.', r.stdout + r.stderr)
        self.assertFalse((self.dir / 'bad.pptx').exists())

if __name__ == '__main__':
    unittest.main()
