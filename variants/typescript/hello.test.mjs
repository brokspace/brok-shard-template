// Runs the built shard against a stand-in for the bus: `node build.mjs && node --test`.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const manifest = JSON.parse(readFileSync(new URL('shard.json', import.meta.url), 'utf8'));

async function* frames(socket) {
    let buffered = Buffer.alloc(0);
    for await (const data of socket) {
        buffered = Buffer.concat([buffered, data]);
        while (buffered.length >= 4 && buffered.length >= 4 + buffered.readUInt32BE(0)) {
            const end = 4 + buffered.readUInt32BE(0);
            yield JSON.parse(buffered.toString('utf8', 4, end));
            buffered = buffered.subarray(end);
        }
    }
}

function send(socket, frame) {
    const data = Buffer.from(JSON.stringify(frame));
    const head = Buffer.alloc(4);
    head.writeUInt32BE(data.length);
    socket.write(Buffer.concat([head, data]));
}

test('greets and exits on shutdown', { timeout: 30_000, skip: process.platform === 'win32' }, async (t) => {
    const dir = mkdtempSync(join(tmpdir(), 'hello-'));
    const endpoint = join(dir, 'bus.sock');
    const server = createServer().listen(endpoint);
    await once(server, 'listening');
    const shard = spawn(process.execPath, [new URL('dist/hello-typescript', import.meta.url).pathname], {
        env: { BROK_ENDPOINT: endpoint, BROK_TOKEN: 't', BROK_SHARD_NAME: manifest.name },
        stdio: ['ignore', 'inherit', 'inherit'],
    });
    t.after(() => {
        shard.kill();
        server.close();
        rmSync(dir, { recursive: true, force: true });
    });
    const exited = once(shard, 'exit');
    const [socket] = await once(server, 'connection');
    const received = frames(socket);
    const next = async () => (await received.next()).value;

    const hello = await next();
    assert.equal(hello.type, 'hello');
    assert.equal(hello.version, manifest.version);
    send(socket, { type: 'welcome' });
    assert.deepEqual((await next()).patterns, manifest.subscribes_to);

    const request = { id: 'r1', topic: `${manifest.name}:hello`, timestamp_ms: 1, payload: { name: 'Ada' } };
    send(socket, { type: 'event', event: request });
    const { event } = await next();
    assert.equal(event.topic, `${manifest.name}:greeting`);
    assert.deepEqual(event.payload, { message: 'Hello, Ada!' });

    send(socket, { type: 'event', event: { id: 's', topic: 'system:shutdown', timestamp_ms: 1 } });
    assert.deepEqual(await exited, [0, null]);
});
