// Déclarations minimales pour les API WebExtension utilisées (Chrome et Firefox).
// Les deux navigateurs exposent les mêmes méthodes en mode promesse ici.

declare const chrome: any;
declare const browser: any;
declare function importScripts(...urls: string[]): void;

interface CrypteNormalizeResult {
  ok: boolean;
  origin?: string;
  error?: string;
}

interface CrypteNativeError {
  code: string;
  message: string;
}

interface CrypteNativeResponse {
  ok: boolean;
  result?: any;
  error?: CrypteNativeError;
}
