import type { PasswordStrengthPresentation } from "#lib/password.ts";
import type { PasswordStrength } from "#lib/types.ts";

export type CopyTarget = "pw" | "user" | "url" | "otp" | "custom";
export type CopiedState = CopyTarget | "";

export type CopyHandler = (
  value: string,
  target: CopyTarget,
) => void | Promise<void>;

export interface PasswordStrengthView
  extends PasswordStrength, PasswordStrengthPresentation {
  length: number;
}
