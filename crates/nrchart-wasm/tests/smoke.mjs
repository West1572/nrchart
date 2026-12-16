import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { initSync, render, version } from '../pkg/nrchart_wasm.js';

const pkg = JSON.parse(readFileSync(new URL('../pkg/package.json', import.meta.url), 'utf8'));
assert.equal(pkg.homepage, 'https://neoregul.com');
assert.equal(pkg.repository.url, 'https://github.com/West1572/nrchart');

const wasm = readFileSync(new URL('../pkg/nrchart_wasm_bg.wasm', import.meta.url));
initSync({ module: wasm });

const source = readFileSync(new URL('../../../examples/example.nrchart', import.meta.url), 'utf8');
const svg = render(source);
assert.ok(svg.startsWith('<svg'));
assert.ok(svg.includes('<title>Example</title>'));
// Twelve signs, ten planets, ten pointers and five aspects.
assert.equal((svg.match(/<path\b/g) ?? []).length, 37);

const themed = 'settings\ntheme iris\nend\nchart';
assert.equal(render(source, { theme: 'neoregul' }), svg);
assert.equal(render(themed, {}), render(themed));
assert.ok(render(themed).includes('#FFFCF6'));
assert.ok(render(themed, { theme: 'slate' }).includes('#20252C'));
const message = "unknown theme 'pink'; expected neoregul, iris, eclipse, classic, slate or ink";
assert.throws(() => render(source, { theme: 'pink' }), (error) => {
    assert.equal(error.message, message);
    assert.equal(error.diagnostics, undefined);
    return true;
});
assert.throws(() => render(themed.replace('iris', 'pink'), { theme: 'ink' }), (error) => {
    assert.deepEqual(error.diagnostics, [{ line: 2, column: 7, message }]);
    return true;
});

assert.throws(() => render('chart\n  Sunn 23:15 Leo\n  Moom 12.25 Pis'), (error) => {
    assert.ok(error instanceof Error);
    assert.match(error.message, /^NRChart: 2 errors in source: 2:3: unknown body 'Sunn'$/);
    assert.deepEqual(error.diagnostics, [
        { line: 2, column: 3, message: "unknown body 'Sunn'" },
        { line: 3, column: 3, message: "unknown body 'Moom'" },
    ]);
    return true;
});

const manifest = readFileSync(new URL('../../../Cargo.toml', import.meta.url), 'utf8');
const workspacePackage = manifest.split('[workspace.package]')[1].split('[')[0];
const expectedVersion = workspacePackage.match(/^version\s*=\s*"([^"]+)"$/m)[1];
assert.equal(version(), expectedVersion);

console.log('NRChart wasm smoke test passed');
