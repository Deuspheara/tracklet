/** A refused or failed request. */
export class ApiError extends Error {
  /** HTTP status; 0 when the server could not be reached. */
  readonly status: number;
  /** The parsed answer, for errors that carry more than a message. */
  readonly body: unknown;

  constructor(message: string, status: number, body: unknown) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.body = body;
  }

  static from(body: unknown, status = 0): ApiError {
    const said =
      typeof body === "object" && body !== null && "error" in body ? String(body.error) : null;
    const message = said ?? (status === 0 ? "Cannot reach the server" : "Something went wrong");
    return new ApiError(message, status, body);
  }
}

export const errorStatus = (error: unknown) => (error instanceof ApiError ? error.status : null);

export const errorMessage = (error: unknown) =>
  error instanceof Error ? error.message : "Something went wrong";
