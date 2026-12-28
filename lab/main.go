package main

import (
	"crypto/rand"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"html"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
)

type order struct {
	ID    int    `json:"id"`
	Owner string `json:"owner"`
	Item  string `json:"item"`
	Note  string `json:"note"`
}

var (
	users  = map[string]string{"demo": "demo1234", "admin": "Tr0ub4dor-lab-only"}
	orders = map[int]order{
		1001: {1001, "demo", "Desk lamp", "leave at the door"},
		1002: {1002, "demo", "USB hub", ""},
		1003: {1003, "admin", "Server key", "FLAG{idor-order-1003}"},
	}
	mu       sync.Mutex
	sessions = map[string]string{}
)

func page(w http.ResponseWriter, title, body string) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	fmt.Fprintf(w, "<!doctype html><html><head><title>%s</title></head><body><nav><a href=\"/\">Home</a> <a href=\"/login\">Login</a> <a href=\"/search?q=lamp\">Search</a> <a href=\"/docs?file=terms.txt\">Terms</a> <a href=\"/account\">Account</a></nav><h1>%s</h1>%s</body></html>", title, title, body)
}

func who(r *http.Request) string {
	c, err := r.Cookie("sid")
	if err != nil {
		return ""
	}
	mu.Lock()
	defer mu.Unlock()
	return sessions[c.Value]
}

func home(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path != "/" {
		http.NotFound(w, r)
		return
	}
	page(w, "Tiny Shop", "<p>Lab shop. Test account: demo / demo1234</p>")
}

func login(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		page(w, "Login", "<form method=\"post\"><input name=\"user\"><input name=\"pass\" type=\"password\"><button>Login</button></form>")
		return
	}
	u, p := r.FormValue("user"), r.FormValue("pass")
	if want, ok := users[u]; !ok || want != p {
		w.WriteHeader(http.StatusUnauthorized)
		page(w, "Login", "<p>Wrong user or password.</p>")
		return
	}
	b := make([]byte, 16)
	if _, err := rand.Read(b); err != nil {
		http.Error(w, "random source failed", http.StatusInternalServerError)
		return
	}
	id := hex.EncodeToString(b)
	mu.Lock()
	sessions[id] = u
	mu.Unlock()
	http.SetCookie(w, &http.Cookie{Name: "sid", Value: id, Path: "/", HttpOnly: true, SameSite: http.SameSiteLaxMode})
	http.Redirect(w, r, "/account", http.StatusSeeOther)
}

func account(w http.ResponseWriter, r *http.Request) {
	u := who(r)
	if u == "" {
		http.Redirect(w, r, "/login", http.StatusSeeOther)
		return
	}
	var b strings.Builder
	fmt.Fprintf(&b, "<p>Signed in as %s</p><ul>", html.EscapeString(u))
	for id := 1001; id <= 1003; id++ {
		if orders[id].Owner == u {
			fmt.Fprintf(&b, "<li><a href=\"/api/orders/%d\">Order %d</a></li>", id, id)
		}
	}
	b.WriteString("</ul>")
	if u == "admin" {
		b.WriteString("<p>FLAG{admin-from-backup-file}</p>")
	}
	page(w, "Account", b.String())
}

func orderAPI(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/json")
	if who(r) == "" {
		w.WriteHeader(http.StatusUnauthorized)
		fmt.Fprint(w, `{"error":"login required"}`)
		return
	}
	id, err := strconv.Atoi(strings.TrimPrefix(r.URL.Path, "/api/orders/"))
	o, ok := orders[id]
	if err != nil || !ok {
		w.WriteHeader(http.StatusNotFound)
		fmt.Fprint(w, `{"error":"no such order"}`)
		return
	}
	if err := json.NewEncoder(w).Encode(o); err != nil {
		log.Print(err)
	}
}

func search(w http.ResponseWriter, r *http.Request) {
	page(w, "Search", "<p>Results for "+r.URL.Query().Get("q")+": none</p>")
}

func safeSearch(w http.ResponseWriter, r *http.Request) {
	page(w, "Help", "<p>Help about "+html.EscapeString(r.URL.Query().Get("q"))+": none</p>")
}

func docs(w http.ResponseWriter, r *http.Request) {
	b, err := os.ReadFile(filepath.Join("/srv/docs", r.URL.Query().Get("file")))
	if err != nil {
		http.Error(w, "file not found", http.StatusNotFound)
		return
	}
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	if _, err := w.Write(b); err != nil {
		log.Print(err)
	}
}

func text(s string) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/plain; charset=utf-8")
		fmt.Fprint(w, s)
	}
}

func main() {
	m := http.NewServeMux()
	m.HandleFunc("/", home)
	m.HandleFunc("/login", login)
	m.HandleFunc("/account", account)
	m.HandleFunc("/api/orders/", orderAPI)
	m.HandleFunc("/search", search)
	m.HandleFunc("/help", safeSearch)
	m.HandleFunc("/docs", docs)
	m.HandleFunc("/robots.txt", text("User-agent: *\nDisallow: /backup/\n"))
	m.HandleFunc("/backup/", text("shop.conf.bak\n"))
	m.HandleFunc("/backup/shop.conf.bak", text("db_host=db\nadmin_user=admin\nadmin_pass=Tr0ub4dor-lab-only\n"))
	log.Print("lab shop on :8080")
	log.Fatal(http.ListenAndServe(":8080", http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		log.Printf("%s %s %s", r.RemoteAddr, r.Method, r.URL.RequestURI())
		m.ServeHTTP(w, r)
	})))
}
