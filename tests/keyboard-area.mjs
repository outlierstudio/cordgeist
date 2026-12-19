// Synthetic DOM events only. No browser, phone or persisted input.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';

const html = readFileSync(new URL('../assets/v1-test-area.html', import.meta.url), 'utf8');
const nodes = new Map();
function querySelector(id) {
  if (!nodes.has(id)) nodes.set(id, {
    style: {}, value: '', textContent: '',
    addEventListener(name, listener) { this[name] = listener; }
  });
  return nodes.get(id);
}
runInNewContext(html.split('<script>')[1].split('</script>')[0], {document: {querySelector}});
const field = querySelector('#ascii');
const status = querySelector('#typed');
const mode = querySelector('#pattern');
const sample = n => String.fromCharCode(97 + n % 26);
const check = (indices, expected) => {
  field.value = indices.map(sample).join('');
  field.input({target: field});
  assert.ok(status.textContent.includes(expected));
  assert.ok(!status.textContent.includes(field.value));
};
mode.value = 'lower';
check([0,1,2,3], 'Mismatches 0');
check([0,2,1,3], 'Mismatches 2');
field.keydown({key:'Enter', repeat:false});
field.keydown({key:'Enter', repeat:true});
assert.match(status.textContent,/Enter 1\b/);
querySelector('#clear').click();
assert.equal(field.value.length,0);
assert.match(status.textContent,/Enter 0\b/);
for (const [name, codes] of [
  ['digits', Array.from({length:10},(_,i)=>48+i)],
  ['shift', [33,64,35,36,37,94,38,42,40,41]],
  ['printable', Array.from({length:95},(_,i)=>32+i)]
]) {
  mode.value = name;
  mode.change();
  field.value = String.fromCharCode(...codes).repeat(2);
  field.input({target:field});
  assert.match(status.textContent,/Mismatches 0$/);
  field.value = field.value.slice(1);
  field.input({target:field});
  assert.doesNotMatch(status.textContent,/Mismatches 0$/);
}
