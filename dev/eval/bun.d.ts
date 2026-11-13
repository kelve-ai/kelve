// The little of Bun's own modules the eval tooling uses, typed here so the
// web app's typecheck (which covers dev/) needs no package for them.

declare module 'bun:sqlite' {
  type Value = string | number | bigint | boolean | null | Uint8Array
  export interface Statement<Row> {
    all(...params: Value[]): Row[]
    get(...params: Value[]): Row | null
    run(...params: Value[]): { lastInsertRowid: number | bigint; changes: number }
  }
  export class Database {
    constructor(filename: string, options?: { readonly?: boolean; create?: boolean })
    query<Row = Record<string, unknown>>(sql: string): Statement<Row>
    exec(sql: string): void
    transaction<A extends unknown[]>(fn: (...args: A) => void): (...args: A) => void
    close(): void
  }
}

declare module 'bun:test' {
  export function test(name: string, fn: () => unknown, timeout?: number): void
  export function describe(name: string, fn: () => void): void
  export function beforeAll(fn: () => unknown, timeout?: number): void
  export function afterAll(fn: () => unknown, timeout?: number): void
}
