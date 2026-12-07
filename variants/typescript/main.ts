// A Brokspace shard in TypeScript, with Node's standard library only.
//
// On `<name>:hello` {name} it publishes `<name>:greeting` {message}: a new
// event, not a reply, so anyone subscribed sees it. The protocol: https://github.com/brokspace/brok-sdk (docs/protocol.md).
//
// The installed file runs from inside the workspace, whose package.json decides
// whether Node reads it as CommonJS or as a module. `process.getBuiltinModule`
// works in both, so there is no `import` or `require` here.
const net = process.getBuiltinModule('node:net');
const { randomUUID } = process.getBuiltinModule('node:crypto');

const VERSION = '0.1.0'; // the same as in shard.json
const MAX_FRAME_BYTES = 16 * 1024 * 1024;

interface BusEvent {
    id: string;
    topic: string;
    timestamp_ms: number;
    payload?: any;
}
type ServerFrame = { type: 'welcome' } | { type: 'event'; event: BusEvent } | { type: 'error'; message: string };

/** Your logic: a plain function, no bus involved. */
function greet(payload: any): { message: string } {
    const name = typeof payload?.name === 'string' && payload.name.trim() ? payload.name : 'world';
    return { message: `Hello, ${name}!` };
}

// stdout and stderr both end up in the shard's log. Never log the token.
const log = (message: string): void => console.error(message);

const name: string = process.env.BROK_SHARD_NAME!;
const socket = net.createConnection(process.env.BROK_ENDPOINT!);
let welcomed = false;

/** Frames are JSON preceded by their length, four bytes big endian. */
function send(frame: object): void {
    const data = Buffer.from(JSON.stringify(frame));
    const head = Buffer.alloc(4);
    head.writeUInt32BE(data.length);
    socket.write(Buffer.concat([head, data]));
}

function exit(code: number): void {
    socket.end(() => process.exit(code));
}

function handle(frame: ServerFrame): void {
    if (!welcomed) {
        if (frame.type !== 'welcome') {
            log(`the bus refused the connection: ${frame.type === 'error' ? frame.message : frame.type}`);
            exit(1);
            return;
        }
        welcomed = true;
        send({ type: 'subscribe', patterns: [`${name}:hello`] });
        log('ready');
        return;
    }
    if (frame.type === 'error') log(`bus error: ${frame.message}`);
    if (frame.type !== 'event') return;
    const { topic, payload } = frame.event;
    if (topic === 'system:shutdown') {
        exit(0);
    } else if (topic === `${name}:hello`) {
        const event: BusEvent = {
            id: randomUUID(),
            topic: `${name}:greeting`,
            timestamp_ms: Date.now(),
            payload: greet(payload),
        };
        send({ type: 'publish', event });
    }
}

let buffered = Buffer.alloc(0);
socket.on('connect', () =>
    send({ type: 'hello', protocol: 1, name, version: VERSION, token: process.env.BROK_TOKEN }),
);
socket.on('data', (data: Buffer) => {
    // One read may hold part of a frame, or several.
    buffered = Buffer.concat([buffered, data]);
    while (buffered.length >= 4) {
        const end = 4 + buffered.readUInt32BE(0);
        if (end > 4 + MAX_FRAME_BYTES) {
            log('the bus announced a frame that is too large');
            process.exitCode = 1;
            socket.destroy();
            return;
        }
        if (buffered.length < end) return;
        handle(JSON.parse(buffered.toString('utf8', 4, end)));
        buffered = buffered.subarray(end);
    }
});
// A closed connection is a normal end; failing to connect is not.
socket.on('error', (error: Error) => {
    log(`bus connection: ${error.message}`);
    if (!welcomed) process.exitCode = 1;
});
