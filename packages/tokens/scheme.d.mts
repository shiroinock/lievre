type Mode = 'paper' | 'ink';
/** One pair of contrast-rules.json: exactly one of min, above, max. */
export type Rule = {
  fg: string;
  bg: string;
  min?: number;
  above?: number;
  max?: number;
  rule: string;
  modes?: Mode[];
};
export type SchemeColors = Record<string, string>;
export type Scheme = { name: string; title?: string; paper: SchemeColors; ink: SchemeColors };
export type Measured = Rule & { mode: Mode; value: number; ok: boolean };
export const RULES: Rule[];
export const MODES: Mode[];
export const LIEVRE: Scheme & { title: string; lievre: 1 };
export function resolve(set: SchemeColors, name: string, seen?: string[]): string;
export function over(hex: string, below: string): string;
export function luminance(hex: string): number;
export function ratio(a: string, b: string): number;
export function passes(rule: Rule, value: number): boolean;
export function failureLine(measured: Measured): string;
export function measure(scheme: Scheme): Measured[];
export function checkScheme(scheme: Scheme): {
  total: number;
  failures: { line: string; rule: string }[];
};
export const NAMES: string[];
export function readScheme(
  json: unknown,
  options?: { proposed?: string[] },
): {
  scheme?: Scheme & { title: string };
  errors: string[];
  warnings: string[];
};
export function refusal(name: string, reasons: string[]): string;
