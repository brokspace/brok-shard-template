#!/bin/sh
set -e
rm -rf out/test
javac --release 17 -Xlint:all -Werror -d out/test Main.java Greeting.java Json.java GreetingTest.java
java -cp out/test GreetingTest
