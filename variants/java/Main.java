// A Brokspace shard in Java 17 or newer, with the standard library only.
//
// On `<name>:hello` {name} it publishes `<name>:greeting` {message}: a new
// event, not a reply, so anyone subscribed sees it. The protocol: https://github.com/brokspace/brok-sdk (docs/protocol.md).
//
// brok installs it on Linux and macOS, where the bus is a Unix socket.
import java.io.IOException;
import java.net.UnixDomainSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.SocketChannel;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

public class Main {
    static final String VERSION = "0.1.0"; // the same as in shard.json
    static final int MAX_FRAME_BYTES = 16 * 1024 * 1024;
    static SocketChannel channel;

    public static void main(String[] args) throws IOException {
        String name = System.getenv("BROK_SHARD_NAME");
        channel = SocketChannel.open(UnixDomainSocketAddress.of(System.getenv("BROK_ENDPOINT")));
        send(object("type", "hello", "protocol", 1, "name", name, "version", VERSION,
                "token", System.getenv("BROK_TOKEN")));
        Map<String, Object> welcome = receive();
        if (welcome == null || !"welcome".equals(welcome.get("type"))) {
            log("the bus refused the connection: " + (welcome == null ? null : welcome.get("message")));
            System.exit(1);
        }
        send(object("type", "subscribe", "patterns", List.of(name + ":hello")));
        log("ready");

        for (Map<String, Object> frame = receive(); frame != null; frame = receive()) {
            if ("error".equals(frame.get("type"))) {
                log("bus error: " + frame.get("message"));
            }
            if (!"event".equals(frame.get("type"))) {
                continue;
            }
            Map<String, Object> event = Json.object(frame.get("event"));
            if ("system:shutdown".equals(event.get("topic"))) {
                break;
            }
            if ((name + ":hello").equals(event.get("topic"))) {
                send(object("type", "publish", "event", object(
                        "id", UUID.randomUUID().toString(), "topic", name + ":greeting",
                        "timestamp_ms", System.currentTimeMillis(),
                        "payload", object("message", Greeting.greet(Json.object(event.get("payload")).get("name"))))));
            }
        }
    }

    /** stdout and stderr both end up in the shard's log. Never log the token. */
    static void log(String message) {
        System.err.println(message);
    }

    /** An ordered map from alternating keys and values. */
    static Map<String, Object> object(Object... pairs) {
        Map<String, Object> map = new LinkedHashMap<>();
        for (int i = 0; i < pairs.length; i += 2) {
            map.put((String) pairs[i], pairs[i + 1]);
        }
        return map;
    }

    /** Frames are JSON preceded by their length, four bytes big endian. */
    static void send(Map<String, Object> frame) throws IOException {
        byte[] data = Json.write(frame).getBytes(StandardCharsets.UTF_8);
        ByteBuffer out = ByteBuffer.allocate(4 + data.length).putInt(data.length).put(data).flip();
        while (out.hasRemaining()) {
            channel.write(out);
        }
    }

    /** The next frame, or null when the bus closed the connection. */
    static Map<String, Object> receive() throws IOException {
        ByteBuffer head = read(4);
        if (head == null) {
            return null;
        }
        int length = head.getInt();
        if (length < 0 || length > MAX_FRAME_BYTES) {
            throw new IOException("the bus announced a frame that is too large");
        }
        ByteBuffer body = read(length);
        return body == null ? null : Json.object(Json.read(StandardCharsets.UTF_8.decode(body).toString()));
    }

    static ByteBuffer read(int length) throws IOException {
        ByteBuffer in = ByteBuffer.allocate(length);
        while (in.hasRemaining()) {
            if (channel.read(in) < 0) {
                return null;
            }
        }
        return in.flip();
    }
}
