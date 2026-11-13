// The tests' stand-in for kelve's own model: both providers' endpoints for
// a model, answered at once, so no test ever reaches a real provider or
// spends anything. kelve reaches it through KELVE_MODEL_URL. A key with
// `wrong` in it is turned away, as a provider turns away a key it doesn't
// know.

import { createServer, type IncomingMessage, type ServerResponse } from 'node:http'

function send(res: ServerResponse, status: number, body: unknown) {
  res.writeHead(status, { 'content-type': 'application/json' })
  res.end(JSON.stringify(body))
}

function answer(req: IncomingMessage, res: ServerResponse) {
  const key = String(req.headers['x-api-key'] ?? req.headers.authorization ?? '')
  if (!key || key.includes('wrong')) return send(res, 401, { type: 'error', error: { type: 'authentication_error', message: 'invalid key' } })
  const path = new URL(req.url ?? '/', 'http://stand-in').pathname
  if (req.method === 'GET' && path.startsWith('/v1/models/')) return send(res, 200, { id: path.slice('/v1/models/'.length), type: 'model' })
  return send(res, 404, { type: 'error', error: { type: 'not_found_error', message: path } })
}

/** The stand-in model, on its own port: where it is, and how to stop it. */
export async function startModel(port: number) {
  const server = createServer(answer)
  await new Promise<void>((done, fail) => {
    server.once('error', fail)
    server.listen(port, '127.0.0.1', () => done())
  })
  return { url: `http://127.0.0.1:${port}`, stop: () => server.close() }
}
