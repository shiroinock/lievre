import type { TokenFile } from './build-tokens.mjs';

type Colors = Record<string, string>;
export type SchemeFile = { name: string; title: string; paper: Colors; ink: Colors };
export type Proposed = { paper: Colors; ink: Colors };
export const GPUI: URL;
export const RUST_OUT: URL;
export function readGpuiInputs(dir?: URL): { schemes: SchemeFile[]; proposed: Proposed };
export function buildRust(
  tokens: TokenFile,
  inputs?: { schemes?: SchemeFile[]; proposed?: Proposed },
): { source: string; warnings: string[] };
