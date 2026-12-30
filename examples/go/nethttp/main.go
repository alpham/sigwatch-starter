package main

import (
	"fmt"
	"log"
	"net/http"
	"os/exec"
	"time"

	"bpfagent"
)

func main() {
	mux := http.NewServeMux()

	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		ok(w)
	})
	mux.HandleFunc("GET /slow", func(w http.ResponseWriter, r *http.Request) {
		time.Sleep(3 * time.Second)
		ok(w)
	})
	mux.HandleFunc("GET /shell", func(w http.ResponseWriter, r *http.Request) {
		run(w, "id")
	})
	mux.HandleFunc("GET /shell-late", func(w http.ResponseWriter, r *http.Request) {
		run(w, "(sleep 2; id) &")
	})

	log.Print("listening on http://127.0.0.1:8125")
	log.Fatal(http.ListenAndServe("127.0.0.1:8125", bpfagent.Middleware(mux)))
}

func run(w http.ResponseWriter, command string) {
	if err := exec.Command("sh", "-c", command).Run(); err != nil {
		http.Error(w, err.Error(), http.StatusInternalServerError)
		return
	}
	ok(w)
}

func ok(w http.ResponseWriter) {
	w.Header().Set("Content-Type", "application/json")
	fmt.Fprintln(w, `{"ok":true}`)
}
