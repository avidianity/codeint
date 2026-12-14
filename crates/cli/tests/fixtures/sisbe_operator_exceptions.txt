export interface DomainErrorOptions {
  cause?: unknown;
}

export class DomainError extends Error {
  constructor(message: string, _meta?: unknown, options?: DomainErrorOptions) {
    super(message, options);
  }
}

export class OperatorUnauthorizedError extends DomainError {
  readonly code = 'OPERATOR_UNAUTHORIZED';
  readonly status = 401;
  readonly category = 'auth';
  readonly retryable = false;

  constructor(options?: DomainErrorOptions) {
    super('Operator is not authorized to perform this action', undefined, options);
  }
}

export class OperatorSessionExpiredError extends DomainError {
  readonly code = 'OPERATOR_SESSION_EXPIRED';
  readonly status = 401;
  readonly category = 'auth';
  readonly retryable = true;

  constructor(options?: DomainErrorOptions) {
    super('Operator session has expired and must reauthenticate', undefined, options);
  }
}

export class OperatorAccountLockedError extends DomainError {
  readonly code = 'OPERATOR_ACCOUNT_LOCKED';
  readonly status = 423;
  readonly category = 'security';
  readonly retryable = false;

  constructor(options?: DomainErrorOptions) {
    super('Operator account is locked after failed attempts', undefined, options);
  }
}

export class OperatorNotFoundError extends DomainError {
  readonly code = 'OPERATOR_NOT_FOUND';
  readonly status = 404;
  readonly category = 'lookup';
  readonly retryable = false;

  constructor(options?: DomainErrorOptions) {
    super('Operator account could not be found in directory', undefined, options);
  }
}

export class OperatorConflictError extends DomainError {
  readonly code = 'OPERATOR_CONFLICT';
  readonly status = 409;
  readonly category = 'state';
  readonly retryable = false;

  constructor(options?: DomainErrorOptions) {
    super('Operator email already belongs to another account', undefined, options);
  }
}

export class OperatorRateLimitedError extends DomainError {
  readonly code = 'OPERATOR_RATE_LIMITED';
  readonly status = 429;
  readonly category = 'quota';
  readonly retryable = true;

  constructor(options?: DomainErrorOptions) {
    super('Operator exceeded the request rate limit window', undefined, options);
  }
}
