import { readFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { createHash } from 'node:crypto';

// Run with node tests/panel-lifecycle.mjs. Exercise the real tray-panel script
// without opening Glide, installing hooks or capturing the desktop.
const html = readFileSync(new URL('../ui/panel.html', import.meta.url), 'utf8');
const rust = readFileSync(new URL('../src/panel.rs', import.meta.url), 'utf8');
const source = html.match(/<script>([\s\S]*?)<\/script>/)[1];
new vm.Script(source, { filename: 'panel.html' });
const digest=createHash('sha256').update(source.replace(/\r\n?/g,'\n')).digest('base64');
assert(rust.includes("sha256-"+digest), 'CSP only accepts exact bundled panel script');
assert.match(rust, /connect-src 'none'/);
assert.match(rust, /evaluate_script\(&format!\("shut\(\{count\}\)"\)\)/);
assert.match(rust, /window\.set_visible\(false\);[\s\S]*?\*behind\.lock\(\)\.unwrap\(\) = Vec::new\(\);[\s\S]*?evaluate_script\(&format!\("releasePicture\(\{count\}\)"\)\)/);

const start = source.indexOf(' let picture=0,opening=false;');
const end = source.indexOf(" addEventListener('keydown'", start);
assert(start >= 0 && end > start, 'tray lifecycle source not found');

const scheduled = [];
const decoder = [];
const attrs = [null, null];
let gone = true;
const images = attrs.map((_, i) => ({
  set src(s) { attrs[i] = s; },
  decode() { return new Promise((resolve, reject) => decoder.push({ resolve, reject })); },
  removeAttribute(name) {
    assert.equal(name, 'src');
    attrs[i] = null;
  }
}));
const P = {
  classList: {
    add(s) { assert.equal(s, 'gone'); gone = true; },
    remove(s) { assert.equal(s, 'gone'); gone = false; }
  }
};
const ctx = vm.createContext({
  all(sel) { assert.equal(sel, '.behind'); return images; },
  P,
  requestAnimationFrame(f) { scheduled.push(f); }
});
vm.runInContext('let show=()=>{},shut=show,releasePicture=show;' + source.slice(start, end), ctx);
const go = code => vm.runInContext(code, ctx);

const initial = go('show(1)');
assert.deepEqual(attrs, ['/behind?1', '/behind?1']);
decoder.splice(0).forEach(d => d.resolve());
await initial;
scheduled.shift()();
assert.equal(gone, false, 'first opening should display');

go('shut(1)');
assert.equal(gone, true);
assert.deepEqual(attrs, ['/behind?1', '/behind?1'], 'closing animation retains images');
go('releasePicture(1)');
assert.deepEqual(attrs, [null, null], 'native hide releases image src');

const slow = go('show(2)');
const old = decoder.splice(0);
go('shut(2)');
go('releasePicture(2)');
assert.deepEqual(attrs, [null, null]);

const newer = go('show(3)');
go('releasePicture(2)');
assert.deepEqual(attrs, ['/behind?3', '/behind?3'], 'stale release cannot clear current photos');
old.forEach(d => d.resolve());
await slow;
scheduled.shift()();
assert.equal(gone, true, 'stale decode cannot reopen panel');

decoder.splice(0).forEach(d => d.resolve());
await newer;
scheduled.shift()();
assert.equal(gone, false, 'new decode opens panel');
go('shut(2)');
assert.equal(gone, false, 'stale shut cannot close current panel');
go('shut(3)');
go('releasePicture(3)');
assert.equal(gone, true);
assert.deepEqual(attrs, [null, null]);

const broken = go('show(4)');
decoder.splice(0).forEach(d => d.reject(new Error('decode failed')));
await broken;
scheduled.shift()();
assert.equal(gone, false, 'capture decode failure still opens panel');

console.log('PASS: panel script syntax, native lifecycle calls, and six lifecycle/slow-decode/stale close/release scenarios against the exact source');
