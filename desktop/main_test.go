package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestValidation(t *testing.T) {
	for _, link := range []string{"https://youtu.be.evil.org/video", "file:///tmp/1", "https://youtube.com@evil.org/a", "--help", "http://youtube.com/a"} {
		if _, e := (Job{link, "MP4", "720", 0, 0}).args("/tmp"); e == nil {
			t.Fatal(link)
		}
	}
	j := Job{"https://www.youtube.com/watch?v=example", "MP4", "720", 5, 3}
	if _, e := j.args("/tmp"); e == nil {
		t.Fatal("backward range")
	}
	j.End = 8
	a, e := j.args("/tmp")
	if e != nil || !strings.Contains(strings.Join(a, " "), "*5-8") || a[len(a)-1] != j.Link {
		t.Fatal(a, e)
	}
}
func TestMedia(t *testing.T) {
	if os.Getenv("TEST_MEDIA") == "" {
		t.Skip()
	}
	dir := t.TempDir()
	video := filepath.Join(dir, "fixture.mp4")
	run := func(name string, args ...string) {
		if out, e := exec.Command(name, args...).CombinedOutput(); e != nil {
			t.Fatalf("%v %s", e, out)
		}
	}
	run("ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=10", "-f", "lavfi", "-i", "sine", "-t", "4", "-c:v", "mpeg4", "-c:a", "aac", video)
	info := filepath.Join(dir, "info.json")
	if e := os.WriteFile(info, []byte(fmt.Sprintf(`{"id":"sample","title":"Test","url":"file://%s","ext":"mp4","height":240,"acodec":"aac","vcodec":"mpeg4","extractor":"generic","extractor_key":"Generic","webpage_url":"https://example.org/video","duration":4}`, video)), 0600); e != nil {
		t.Fatal(e)
	}
	for _, format := range []string{"MP4", "MP3"} {
		j := Job{"https://youtu.be/example", format, "720", 0, 0}
		a, e := j.args(dir)
		if e != nil {
			t.Fatal(e)
		}
		run("yt-dlp", append(a[:len(a)-2], "--enable-file-urls", "--load-info-json", info)...)
		run("ffprobe", "-v", "error", filepath.Join(dir, "Test [sample]."+strings.ToLower(format)))
	}
}
