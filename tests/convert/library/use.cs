// Calls the library that Lakerek made, from C#. Every line that's wrong is shown, and "ok" at the end when none is
using System;
using System.Collections.Generic;
using System.Threading;
using ShopPricesLibrary;

public static class Program
{
    static int wrong = 0;
    static void Same(string what, object got, object want)
    {
        if (!Equals(got, want)) { wrong++; Console.WriteLine("WRONG " + what + ": " + got + ", not " + want); }
    }
    public static int Main()
    {
        Same("a number", ShopPrices.AddTax(100), 118.0);
        Same("a second number", ShopPrices.AddTax(100, 0.05), 105.0);
        Same("it remembers", ShopPrices.HowMany(), 2.0);
        Same("yes", ShopPrices.IsCheap(20), true);
        Same("no", ShopPrices.IsCheap(200), false);
        Same("letters from every language", ShopPrices.Greet("Zoë 🙂"), "Namaste Zoë 🙂, नमस्ते!");
        Same("an empty text", ShopPrices.Greet(""), "Namaste , नमस्ते!");
        Same("no text at all", ShopPrices.Greet(null), "Namaste , नमस्ते!");
        Same("a list of numbers", ShopPrices.Average(new double[] { 1, 2, 6 }), 3.0);
        Same("JSON", ShopPrices.CountWordsJson("[\"a b\", \"b\"]"), "{\"a\":1,\"b\":2}");
        try { ShopPrices.Withdraw(10, 20); Same("a problem", "nothing happened", "a problem"); }
        catch (LakerekProblem e) { Same("a problem", e.Message, "There's only 10 left"); }
        Same("it works again after a problem", ShopPrices.Withdraw(10, 4), 6.0);
        try { ShopPrices.CountWordsJson("[1, 2"); Same("bad JSON", "nothing happened", "a problem"); }
        catch (LakerekProblem e) { Same("bad JSON", e.Message.Contains("isn't JSON"), true); }
        ShopPrices.Hello();

        // many threads at once
        var threads = new List<Thread>();
        int bad = 0;
        for (int i = 0; i < 8; i++)
        {
            int n = i;
            var t = new Thread(() =>
            {
                for (int k = 0; k < 500; k++)
                {
                    if (ShopPrices.Greet("n" + n) != "Namaste n" + n + ", नमस्ते!") Interlocked.Increment(ref bad);
                    try { ShopPrices.Withdraw(n, 100); Interlocked.Increment(ref bad); }
                    catch (LakerekProblem e) { if (e.Message != "There's only " + n + " left") Interlocked.Increment(ref bad); }
                }
            });
            threads.Add(t);
            t.Start();
        }
        threads.ForEach(t => t.Join());
        Same("many threads", bad, 0);
#if NET5_0_OR_GREATER
        // today's .NET gets real classes too
        var things = new List<Product> { new Product { Name = "Mug", Price = 200, Tags = new List<string> { "kitchen", "blå" } }, new Product { Name = "Lamp", Price = 900, Sold = true } };
        Bill b = ShopPrices.Sale(things, 50);
        Same("a class back", b.Total, 150.0);
        Same("its list", b.Lines.Count + " " + b.Lines[0].Name + " " + b.Lines[0].Tags[1], "1 Mug blå");
        Same("a list of text", string.Join("|", ShopPrices.WordsIn("one two").ToArray()), "one|two");
        Same("a dictionary", ShopPrices.CountWords(new List<string> { "x y", "y" })["y"], 2.0);
#endif
        Console.WriteLine(wrong == 0 ? "ok" : wrong + " wrong");
        return wrong == 0 ? 0 : 1;
    }
}
