import { render, type RenderOptions, type NrchartError } from '../pkg/nrchart_wasm.js';

const options: RenderOptions = { theme: 'ink' };
const results: string[] = [
    render('chart'), render('chart', undefined), render('chart', null),
    render('chart', {}), render('chart', options),
];
// @ts-expect-error Theme names must be strings.
render('chart', { theme: 42 });

declare const error: NrchartError;
const cause: Error = error;
const diagnostics: Array<{ line: number; column: number; message: string }> = error.diagnostics;
