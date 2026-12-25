const NAMES: &str = "
Array ArrayBuffer Atomics BigInt BigInt64Array BigUint64Array Boolean DataView Date Error EvalError
FinalizationRegistry Float32Array Float64Array Infinity Int16Array Int32Array Int8Array Intl Iterator JSON
Map Math NaN Number Object Promise Proxy RangeError ReferenceError Reflect RegExp Set SharedArrayBuffer
String Symbol SyntaxError TypeError URIError Uint16Array Uint32Array Uint8Array Uint8ClampedArray
WeakMap WeakRef WeakSet AggregateError arguments decodeURI decodeURIComponent encodeURI encodeURIComponent
escape unescape globalThis isFinite isNaN parseFloat parseInt undefined
Awaited Capitalize ConstructorParameters Exclude Extract InstanceType Iterable AsyncIterable
IterableIterator AsyncIterableIterator Generator AsyncGenerator Lowercase NoInfer NonNullable Omit
OmitThisParameter Parameters Partial Pick PromiseLike PromiseSettledResult PropertyDescriptor PropertyKey
Readonly ReadonlyArray ReadonlyMap ReadonlySet Record Required ReturnType ThisParameterType ThisType
Uncapitalize Uppercase ArrayLike ErrorOptions const
after afterAll afterEach assert before beforeAll beforeEach chai context describe expect expectTypeOf
assertType fail fcontext fdescribe fit fspecify ftest it jasmine jest onTestFailed onTestFinished setup
sinon specify spyOn suite suiteSetup suiteTeardown teardown test vi vitest xcontext xdescribe xit
xspecify xtest cy Cypress Bun Deno
__dirname __filename Buffer NodeJS clearImmediate clearInterval clearTimeout console exports module
performance process queueMicrotask require setImmediate setInterval setTimeout structuredClone
AbortController AbortSignal Blob BroadcastChannel ByteLengthQueuingStrategy Crypto CryptoKey CustomEvent
DOMException Event EventSource EventTarget File FormData Headers MessageChannel MessageEvent MessagePort
ReadableStream Request RequestInit Response ResponseInit TextDecoder TextEncoder TransformStream URL
URLSearchParams WebSocket WritableStream atob btoa crypto fetch HeadersInit BodyInit RequestInfo
CSSStyleDeclaration ClipboardEvent DOMParser DOMRect Document DocumentFragment DragEvent Element FileList
FileReader FocusEvent HTMLAnchorElement HTMLButtonElement HTMLCanvasElement HTMLCollection HTMLDivElement
HTMLElement HTMLFormElement HTMLIFrameElement HTMLImageElement HTMLInputElement HTMLLIElement
HTMLLabelElement HTMLOptionElement HTMLSelectElement HTMLSpanElement HTMLTableElement HTMLTextAreaElement
HTMLUListElement Image InputEvent IntersectionObserver KeyboardEvent MouseEvent MutationObserver Node
NodeList PointerEvent ResizeObserver SVGElement ShadowRoot Storage StorageEvent Text TouchEvent UIEvent
WheelEvent Window XMLHttpRequest alert cancelAnimationFrame cancelIdleCallback customElements document
getComputedStyle history localStorage location matchMedia navigator requestAnimationFrame
requestIdleCallback screen self sessionStorage window JSX React
";

pub(super) fn is_runtime_global(name: &str) -> bool {
    NAMES.split_ascii_whitespace().any(|known| known == name)
}
