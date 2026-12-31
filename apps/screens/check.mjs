// Called by check.sh with the folder of its tools.
import { createRequire } from 'node:module';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const BROWSERS = ['chrome 53'];
const here = dirname(fileURLToPath(import.meta.url)), need = createRequire(join(process.argv[2], 'x.js'));
const load = async n => { const m = await import(pathToFileURL(need.resolve(n))); return m.default || m; };
const [eslint, esx, compat, globals, doiuse, postcss] = await Promise.all(['eslint', 'eslint-plugin-es-x', 'eslint-plugin-compat', 'globals', 'doiuse', 'postcss'].map(load));
let bad = 0;
const say = (file, line, what) => { bad++; console.log(`${file}:${line}  ${what}`); };

// These rules go by the name alone: what an iterator has now arrays have always had, and `at` is a word of our own here. That one is looked for as a call.
const off = {};
for (const r of Object.keys(esx.rules)) if (/^no-iterator-prototype-|^no-(array|string)-prototype-at$/.test(r)) off['es-x/' + r] = 'off';
const called = "CallExpression[callee.property.name='at']";

// Everything on one level is known to all files of a folder: they are plain scripts, one after the other.
for (const folder of ['web', 'shell']) {
  const files = [...readFileSync(join(here, folder, 'index.html'), 'utf8').matchAll(/<script src="([\w.]+\.js)"/g)].map(m => m[1]);
  // The frame takes some of its files from the app.
  const own = {}, at = f => existsSync(join(here, folder, f)) ? `${folder}/${f}` : `web/${f}`;
  for (const f of files) for (const m of readFileSync(join(here, at(f)), 'utf8').matchAll(/^(?:const|let|var|function|class) (\w+)/gm)) own[m[1]] = 'writable';
  const lint = new eslint.ESLint({
    cwd: here, overrideConfigFile: true, baseConfig: [
      esx.configs['flat/restrict-to-es2016'], compat.configs['flat/recommended'],
      { files: ['**/*.js'], languageOptions: { sourceType: 'script', ecmaVersion: 'latest', globals: { ...globals.browser, ...own } }, settings: { browsers: BROWSERS, lintAllEsApis: true, 'es-x': { aggressive: true } }, rules: { ...off, 'no-restricted-syntax': ['error', { selector: called, message: 'at() is of 2021' }], 'no-undef': 'error', 'no-dupe-keys': 'error', 'no-unreachable': 'error', 'no-self-assign': 'error' } }
    ]
  });
  for (const r of await lint.lintFiles(files.map(at).filter(f => f.startsWith(folder)))) for (const m of r.messages) say(r.filePath.slice(here.length + 1), m.line, m.message);
  const style = join(here, folder, 'style.css');
  await postcss([doiuse({ browsers: BROWSERS, ignore: ['css-overflow'], onFeatureUsage: u => say(`${folder}/style.css`, u.usage.source.start.line, u.message.split(': ').slice(1).join(': ')) })]).process(readFileSync(style, 'utf8'), { from: style });
}
console.log(bad ? `${bad} things that ${BROWSERS} does not know` : `good: ${BROWSERS} knows all of it`);
process.exit(bad ? 1 : 0);
