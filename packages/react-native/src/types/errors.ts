/** Runtime error thrown by the Ravz SDK with a stable machine-readable `code`. */
export class RavzSdkError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'RavzSdkError';
    this.code = code;
  }
}
