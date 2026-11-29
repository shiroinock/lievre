import type { TokenFile } from './build-tokens.mjs';
import type { Rule } from '../scheme.mjs';

type Colors = Record<string, string>;
export type SchemeFile = { name: string; title: string; paper: Colors; ink: Colors };
export type Proposed = { paper: Colors; ink: Colors };
export type ContrastInputs = {
  rules?: Rule[];
  samples?: SchemeFile[];
  expected?: { pairs: number; schemes: Record<string, string[]> };
};
export const GPUI: URL;
export const RUST_OUT: URL;
export function readGpuiInputs(dir?: URL): { schemes: SchemeFile[]; proposed: Proposed };
export function readContrastInputs(dir?: URL): Required<ContrastInputs>;
export function buildRust(
  tokens: TokenFile,
  inputs?: { schemes?: SchemeFile[]; proposed?: Proposed },
  contrast?: ContrastInputs,
): { source: string; warnings: string[] };
