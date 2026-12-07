/** Your logic: plain code, no bus involved (GreetingTest.java). */
final class Greeting {
    static String greet(Object name) {
        boolean known = name instanceof String text && !text.isBlank();
        return "Hello, " + (known ? name : "world") + "!";
    }
}
