// Run with `sh test.sh`. A real project would use JUnit with Maven or Gradle.
import java.util.Objects;

public class GreetingTest {
    public static void main(String[] args) {
        check("Hello, Ada!", Greeting.greet("Ada"));
        check("Hello, world!", Greeting.greet(null));
        check("Hello, world!", Greeting.greet(" "));
        check("Hello, world!", Greeting.greet(1L));
        System.out.println("ok");
    }

    static void check(String expected, String actual) {
        if (!Objects.equals(expected, actual)) {
            throw new AssertionError("expected " + expected + ", got " + actual);
        }
    }
}
