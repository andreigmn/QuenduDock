Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing.Common,System.Drawing.Primitives,System.Private.Windows.Core,System.Private.Windows.GdiPlus @'
using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
public class Badge {
static GraphicsPath Round(float x,float y,float w,float h,float r){
var p=new GraphicsPath();p.AddArc(x,y,r,r,180,90);p.AddArc(x+w-r,y,r,r,270,90);p.AddArc(x+w-r,y+h-r,r,r,0,90);p.AddArc(x,y+h-r,r,r,90,90);p.CloseFigure();return p;}
public static void Make(){
using(var b=new Bitmap(1024,1024)){
using(var g=Graphics.FromImage(b)){
g.SmoothingMode=SmoothingMode.AntiAlias;g.ScaleTransform(4,4);
var blue=new SolidBrush(Color.FromArgb(33,98,237));var white=Brushes.White;
g.FillPath(blue,Round(0,0,256,256,110));
var head=new GraphicsPath();
head.StartFigure();head.AddBezier(49,122,51,14,205,14,207,122);
head.AddLine(207,122,217,149);head.AddLine(217,149,207,149);head.AddLine(207,149,219,177);head.AddLine(219,177,192,177);
head.AddBezier(192,177,192,211,169,221,128,221);head.AddBezier(128,221,87,221,64,211,64,177);
head.AddLine(64,177,37,177);head.AddLine(37,177,49,149);head.AddLine(49,149,39,149);head.CloseFigure();g.FillPath(white,head);
g.FillPath(blue,Round(112,29,32,55,26));g.FillPath(white,Round(119,17,18,59,18));
g.FillEllipse(blue,65,84,13,20);g.FillEllipse(blue,178,84,13,20);
g.FillPolygon(blue,new Point[]{new Point(57,111),new Point(199,111),new Point(190,130),new Point(66,130)});
for(int x=68;x<=164;x+=30)g.FillPolygon(white,new Point[]{new Point(x,130),new Point(x+15,116),new Point(x+30,130)});
g.FillRectangle(blue,59,132,138,9);
for(int x=68;x<=140;x+=72){
g.FillRectangle(blue,x,138,48,14);g.FillRectangle(blue,x+6,150,36,9);
{for(int i=0;i<3;i++){g.FillRectangle(white,x+5+6*i,133+6*i,6,6);if(i<2)g.FillRectangle(white,x+17+6*i,133+6*i,6,6);}}
}
g.FillRectangle(blue,104,176,7,13);g.FillRectangle(blue,145,176,7,13);g.FillRectangle(blue,104,183,48,7);g.FillRectangle(blue,116,188,24,7);
}
foreach(int n in new int[]{16,20,24,32,40,48,64,128,256}){
using(var thumb=new Bitmap(n,n)){using(var t=Graphics.FromImage(thumb)){t.InterpolationMode=InterpolationMode.HighQualityBicubic;t.PixelOffsetMode=PixelOffsetMode.HighQuality;t.DrawImage(b,0,0,n,n);}
thumb.Save("assets/badge"+n+".png",ImageFormat.Png);}}
}}}
'@
[Badge]::Make()

