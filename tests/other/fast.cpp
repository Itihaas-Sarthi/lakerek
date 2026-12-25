#include <string>
#include <vector>
#include <algorithm>
#include <map>
using namespace std;

template <typename T> T biggest_one(T a, T b) { return a > b ? a : b; }
class Counter { public: int n = 0; int up() { return ++n; } };
static int hidden(int x) { return x; }

string backwards_cpp(const string& t) { string r(t.rbegin(), t.rend()); return r; }
std::vector<double> squares_cpp(int n) { std::vector<double> v; for (int i = 1; i <= n; i++) v.push_back(i * i); return v; }
void sort_cpp(std::vector<double>& v) { sort(v.begin(), v.end()); }
double total_cpp(const vector<double>& v) { double t = 0; for (double x : v) t += x; return t; }
int count_ups(int times) { static Counter c; for (int i = 0; i < times; i++) c.up(); return c.n; }
extern "C" { int from_c_block(int a, int b = 2) { return hidden(a) * b; } }
