/** The mocked API. Each test says what the server answers (`server.use`). */
import { setupServer } from "msw/node";

export const server = setupServer();

/** The address of an API path, as the app asks for it. */
export const api = (path: string) => `${window.location.origin}/api/web${path}`;
