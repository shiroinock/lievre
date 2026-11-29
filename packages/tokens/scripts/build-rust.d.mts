import type { TokenFile } from './build-tokens.mjs';
import type { Rule } from '../scheme.mjs';

type Colors = Record<string, string>;
type FileText = { file: string; text: string };
export type SchemeFile = { name: string; title: string; paper: Colors; ink: Colors };
export type Proposed = { paper: Colors; ink: Colors };
export type ContrastInputs = {
  rules?: Rule[];
  samples?: SchemeFile[];
  expected?: { pairs: number; schemes: Record<string, string[]> };
  shapes?: {
    files: FileText[];
    expected: { files: Record<string, { errors: string[]; warnings: string[] }> };
  };
};
export const GPUI: URL;
export const RUST_OUT: URL;
export function readGpuiInputs(
  dir?: URL,
  tokensDir?: URL,
): { schemes: SchemeFile[]; files: FileText[]; proposed: Proposed };
export function readContrastInputs(dir?: URL): Required<ContrastInputs>;
export function buildRust(
  tokens: TokenFile,
  inputs?: { schemes?: SchemeFile[]; files?: FileText[]; proposed?: Proposed },
  contrast?: ContrastInputs,
): { source: string; warnings: string[] };
