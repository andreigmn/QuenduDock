package main

import (
	"context"
	"crypto/rand"
	_ "embed"
	"encoding/json"
	"fmt"
	"net"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"syscall"
	"time"
)

//go:embed index.html
var page []byte

//go:embed icon.png
var icon []byte

type Job struct {
	Link, Format, Quality string
	Start, End            int
}

func (j Job) args(dir string) ([]string, error) {
	u, e := url.Parse(j.Link)
	if e != nil || u.Scheme != "https" || u.User != nil || u.Port() != "" || u.Path == "" {
		return nil, fmt.Errorf("Paste a complete HTTPS video link.")
	}
	h := strings.ToLower(u.Hostname())
	if h != "youtu.be" && h != "youtube.com" && h != "tiktok.com" && !strings.HasSuffix(h, ".youtube.com") && !strings.HasSuffix(h, ".tiktok.com") {
		return nil, fmt.Errorf("Use a YouTube or TikTok link.")
	}
	if j.Start < 0 || j.Start > 86400 || j.End < 0 || j.End > 86400 || (j.End != 0 && j.End <= j.Start) {
		return nil, fmt.Errorf("End must be after start. Leave it blank for the full length.")
	}
	a := []string{"--ignore-config", "--no-playlist", "--playlist-end", "1", "--no-overwrites", "--no-simulate", "--no-progress", "--print", "after_move:filepath", "-P", dir}
	q := ""
	switch j.Quality {
	case "Best":
	case "2160", "1080", "720", "480":
		q = "[height<=" + j.Quality + "]"
	default:
		return nil, fmt.Errorf("Invalid quality.")
	}
	suffix := ""
	if j.Start+j.End > 0 {
		end := "inf"
		if j.End > 0 {
			end = fmt.Sprint(j.End)
		}
		suffix = fmt.Sprintf(" (%d-%s)", j.Start, end)
		a = append(a, "--download-sections", fmt.Sprintf("*%d-%s", j.Start, end))
	}
	a = append(a, "-o", "%(title).120B [%(id)s]"+suffix+".%(ext)s")
	switch j.Format {
	case "MP4":
		a = append(a, "-f", "bv[ext=mp4]"+q+"+ba[ext=m4a]/b[ext=mp4]"+q, "--merge-output-format", "mp4")
	case "MP3":
		a = append(a, "-f", "ba/b", "-x", "--audio-format", "mp3", "--audio-quality", "192K")
	default:
		return nil, fmt.Errorf("Invalid format.")
	}
	return append(a, "--", j.Link), nil
}

type state struct {
	Busy                     bool
	Message, Folder, Missing string
}

func main() {
	home, err := os.UserHomeDir()
	if err != nil {
		panic(err)
	}
	os.Setenv("PATH", os.Getenv("PATH")+":/opt/homebrew/bin:/usr/local/bin:"+home+"/.local/bin")
	dir := filepath.Join(home, "Downloads", "QuenduDock")
	if p := os.Getenv("XDG_DOWNLOAD_DIR"); filepath.IsAbs(p) {
		dir = filepath.Join(p, "QuenduDock")
	}
	if runtime.GOOS == "linux" {
		if b, e := exec.Command("xdg-user-dir", "DOWNLOAD").Output(); e == nil {
			if path := strings.TrimSpace(string(b)); filepath.IsAbs(path) && filepath.Clean(path) != home {
				dir = filepath.Join(path, "QuenduDock")
			}
		}
	}
	var missing []string
	for _, tool := range []string{"yt-dlp", "ffmpeg", "ffprobe", "deno"} {
		if _, e := exec.LookPath(tool); e != nil {
			missing = append(missing, tool)
		}
	}
	s := state{Folder: dir, Missing: strings.Join(missing, ", "), Message: "Ready"}
	l, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		panic(err)
	}
	origin := "http://" + l.Addr().String()
	key := rand.Text()
	var mu sync.Mutex
	var cancel context.CancelFunc
	last := time.Now()
	go func() {
		for range time.Tick(time.Minute) {
			mu.Lock()
			if !s.Busy && time.Since(last) > 10*time.Minute {
				os.Exit(0)
			}
			mu.Unlock()
		}
	}()
	opener := "xdg-open"
	if runtime.GOOS == "darwin" {
		opener = "open"
	}
	link := origin + "/#" + key
	fmt.Println("Open", link)
	if os.Getenv("QUENDUDOCK_HEADLESS") == "" {
		go exec.Command(opener, link).Run()
	}
	server := http.Server{ReadHeaderTimeout: 5 * time.Second, ReadTimeout: 10 * time.Second, WriteTimeout: 10 * time.Second, Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", "no-store")
		w.Header().Set("Content-Security-Policy", "default-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")
		if r.Host != l.Addr().String() {
			http.Error(w, "Forbidden", 403)
			return
		}
		if r.Method == "GET" && r.URL.Path == "/" {
			w.Header().Set("Content-Type", "text/html; charset=utf-8")
			w.Write(page)
			return
		}
		if r.Method == "GET" && r.URL.Path == "/icon" {
			w.Header().Set("Content-Type", "image/png")
			w.Write(icon)
			return
		}
		if r.Method != "POST" || r.Header.Get("Origin") != origin || r.Header.Get("X-Session") != key {
			http.Error(w, "Forbidden", 403)
			return
		}
		mu.Lock()
		defer mu.Unlock()
		last = time.Now()
		switch r.URL.Path {
		case "/start":
			if s.Busy || s.Missing != "" {
				break
			}
			var j Job
			if json.NewDecoder(http.MaxBytesReader(w, r.Body, 8192)).Decode(&j) != nil {
				http.Error(w, "Invalid input", 400)
				return
			}
			args, e := j.args(dir)
			if e != nil {
				s.Message = e.Error()
				break
			}
			if e = os.MkdirAll(dir, 0755); e != nil {
				s.Message = e.Error()
				break
			}
			ctx, stop := context.WithTimeout(context.Background(), 4*time.Hour)
			cancel = stop
			s.Busy = true
			s.Message = "Saving " + j.Format + "…"
			go func() {
				defer stop()
				cmd := exec.CommandContext(ctx, "yt-dlp", args...)
				cmd.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
				cmd.Cancel = func() error { return syscall.Kill(-cmd.Process.Pid, syscall.SIGKILL) }
				out, e := cmd.Output()
				mu.Lock()
				defer mu.Unlock()
				s.Busy = false
				if ctx.Err() != nil {
					s.Message = "Stopped. Partial files may remain."
				} else if e != nil {
					s.Message = "Could not save this video. Check the link, quality and installed tools."
					if x, ok := e.(*exec.ExitError); ok {
						for _, line := range strings.Split(string(x.Stderr), "\n") {
							if strings.HasPrefix(line, "ERROR:") {
								s.Message = line
								break
							}
						}
					}
				} else if file := strings.TrimSpace(string(out)); file != "" {
					s.Message = "Saved or already present · " + filepath.Base(file)
				} else {
					s.Message = "No file returned. Use a single video link."
				}
			}()
		case "/cancel":
			if s.Busy {
				cancel()
			}
		case "/quit":
			if !s.Busy {
				time.AfterFunc(time.Second, func() { os.Exit(0) })
			}
		case "/status":
		default:
			http.NotFound(w, r)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		json.NewEncoder(w).Encode(s)
	})}
	panic(server.Serve(l))
}
