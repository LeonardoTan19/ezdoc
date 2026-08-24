#set text(cjk-latin-spacing: none)
#let ezdoc-num-table = (
  zhHans: ("一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "二十一", "二十二", "二十三", "二十四", "二十五", "二十六", "二十七", "二十八", "二十九", "三十", "三十一", "三十二", "三十三", "三十四", "三十五", "三十六", "三十七", "三十八", "三十九", "四十", "四十一", "四十二", "四十三", "四十四", "四十五", "四十六", "四十七", "四十八", "四十九", "五十", "五十一", "五十二", "五十三", "五十四", "五十五", "五十六", "五十七", "五十八", "五十九", "六十", "六十一", "六十二", "六十三", "六十四", "六十五", "六十六", "六十七", "六十八", "六十九", "七十", "七十一", "七十二", "七十三", "七十四", "七十五", "七十六", "七十七", "七十八", "七十九", "八十", "八十一", "八十二", "八十三", "八十四", "八十五", "八十六", "八十七", "八十八", "八十九", "九十", "九十一", "九十二", "九十三", "九十四", "九十五", "九十六", "九十七", "九十八", "九十九", "一百", "一百零一", "一百零二", "一百零三", "一百零四", "一百零五", "一百零六", "一百零七", "一百零八", "一百零九", "一百一十", "一百一十一", "一百一十二", "一百一十三", "一百一十四", "一百一十五", "一百一十六", "一百一十七", "一百一十八", "一百一十九", "一百二十", "一百二十一", "一百二十二", "一百二十三", "一百二十四", "一百二十五", "一百二十六", "一百二十七", "一百二十八", "一百二十九", "一百三十", "一百三十一", "一百三十二", "一百三十三", "一百三十四", "一百三十五", "一百三十六", "一百三十七", "一百三十八", "一百三十九", "一百四十", "一百四十一", "一百四十二", "一百四十三", "一百四十四", "一百四十五", "一百四十六", "一百四十七", "一百四十八", "一百四十九", "一百五十", "一百五十一", "一百五十二", "一百五十三", "一百五十四", "一百五十五", "一百五十六", "一百五十七", "一百五十八", "一百五十九", "一百六十", "一百六十一", "一百六十二", "一百六十三", "一百六十四", "一百六十五", "一百六十六", "一百六十七", "一百六十八", "一百六十九", "一百七十", "一百七十一", "一百七十二", "一百七十三", "一百七十四", "一百七十五", "一百七十六", "一百七十七", "一百七十八", "一百七十九", "一百八十", "一百八十一", "一百八十二", "一百八十三", "一百八十四", "一百八十五", "一百八十六", "一百八十七", "一百八十八", "一百八十九", "一百九十", "一百九十一", "一百九十二", "一百九十三", "一百九十四", "一百九十五", "一百九十六", "一百九十七", "一百九十八", "一百九十九", "二百", "二百零一", "二百零二", "二百零三", "二百零四", "二百零五", "二百零六", "二百零七", "二百零八", "二百零九", "二百一十", "二百一十一", "二百一十二", "二百一十三", "二百一十四", "二百一十五", "二百一十六", "二百一十七", "二百一十八", "二百一十九", "二百二十", "二百二十一", "二百二十二", "二百二十三", "二百二十四", "二百二十五", "二百二十六", "二百二十七", "二百二十八", "二百二十九", "二百三十", "二百三十一", "二百三十二", "二百三十三", "二百三十四", "二百三十五", "二百三十六", "二百三十七", "二百三十八", "二百三十九", "二百四十", "二百四十一", "二百四十二", "二百四十三", "二百四十四", "二百四十五", "二百四十六", "二百四十七", "二百四十八", "二百四十九", "二百五十", "二百五十一", "二百五十二", "二百五十三", "二百五十四", "二百五十五", "二百五十六", "二百五十七", "二百五十八", "二百五十九", "二百六十", "二百六十一", "二百六十二", "二百六十三", "二百六十四", "二百六十五", "二百六十六", "二百六十七", "二百六十八", "二百六十九", "二百七十", "二百七十一", "二百七十二", "二百七十三", "二百七十四", "二百七十五", "二百七十六", "二百七十七", "二百七十八", "二百七十九", "二百八十", "二百八十一", "二百八十二", "二百八十三", "二百八十四", "二百八十五", "二百八十六", "二百八十七", "二百八十八", "二百八十九", "二百九十", "二百九十一", "二百九十二", "二百九十三", "二百九十四", "二百九十五", "二百九十六", "二百九十七", "二百九十八", "二百九十九", "三百", "三百零一", "三百零二", "三百零三", "三百零四", "三百零五", "三百零六", "三百零七", "三百零八", "三百零九", "三百一十", "三百一十一", "三百一十二", "三百一十三", "三百一十四", "三百一十五", "三百一十六", "三百一十七", "三百一十八", "三百一十九", "三百二十", "三百二十一", "三百二十二", "三百二十三", "三百二十四", "三百二十五", "三百二十六", "三百二十七", "三百二十八", "三百二十九", "三百三十", "三百三十一", "三百三十二", "三百三十三", "三百三十四", "三百三十五", "三百三十六", "三百三十七", "三百三十八", "三百三十九", "三百四十", "三百四十一", "三百四十二", "三百四十三", "三百四十四", "三百四十五", "三百四十六", "三百四十七", "三百四十八", "三百四十九", "三百五十", "三百五十一", "三百五十二", "三百五十三", "三百五十四", "三百五十五", "三百五十六", "三百五十七", "三百五十八", "三百五十九", "三百六十", "三百六十一", "三百六十二", "三百六十三", "三百六十四", "三百六十五", "三百六十六", "三百六十七", "三百六十八", "三百六十九", "三百七十", "三百七十一", "三百七十二", "三百七十三", "三百七十四", "三百七十五", "三百七十六", "三百七十七", "三百七十八", "三百七十九", "三百八十", "三百八十一", "三百八十二", "三百八十三", "三百八十四", "三百八十五", "三百八十六", "三百八十七", "三百八十八", "三百八十九", "三百九十", "三百九十一", "三百九十二", "三百九十三", "三百九十四", "三百九十五", "三百九十六", "三百九十七", "三百九十八", "三百九十九", "四百", "四百零一", "四百零二", "四百零三", "四百零四", "四百零五", "四百零六", "四百零七", "四百零八", "四百零九", "四百一十", "四百一十一", "四百一十二", "四百一十三", "四百一十四", "四百一十五", "四百一十六", "四百一十七", "四百一十八", "四百一十九", "四百二十", "四百二十一", "四百二十二", "四百二十三", "四百二十四", "四百二十五", "四百二十六", "四百二十七", "四百二十八", "四百二十九", "四百三十", "四百三十一", "四百三十二", "四百三十三", "四百三十四", "四百三十五", "四百三十六", "四百三十七", "四百三十八", "四百三十九", "四百四十", "四百四十一", "四百四十二", "四百四十三", "四百四十四", "四百四十五", "四百四十六", "四百四十七", "四百四十八", "四百四十九", "四百五十", "四百五十一", "四百五十二", "四百五十三", "四百五十四", "四百五十五", "四百五十六", "四百五十七", "四百五十八", "四百五十九", "四百六十", "四百六十一", "四百六十二", "四百六十三", "四百六十四", "四百六十五", "四百六十六", "四百六十七", "四百六十八", "四百六十九", "四百七十", "四百七十一", "四百七十二", "四百七十三", "四百七十四", "四百七十五", "四百七十六", "四百七十七", "四百七十八", "四百七十九", "四百八十", "四百八十一", "四百八十二", "四百八十三", "四百八十四", "四百八十五", "四百八十六", "四百八十七", "四百八十八", "四百八十九", "四百九十", "四百九十一", "四百九十二", "四百九十三", "四百九十四", "四百九十五", "四百九十六", "四百九十七", "四百九十八", "四百九十九", "五百"),
)
#let ezdoc-num-page(n, style) = {
  if style == "arabic" or n < 1 or n > 500 { str(n) }
  else { ezdoc-num-table.at(style, default: ()).at(n - 1, default: str(n)) }
}
#let ezdoc-num-h(..nums) = {
  let values = nums.pos()
  let level = values.len()
  let n = values.last()
  if level == 2 { "" + ezdoc-num-page(n, "zhHans") + "、" }
  else if level == 3 { "（" + ezdoc-num-page(n, "zhHans") + "）" }
  else if level == 4 { "" + ezdoc-num-page(n, "arabic") + "．" }
  else { "" }
}
#let ezdoc-local-eval(value) = eval(value)
#let ezdoc-local(path, value, body) = {
  if path.ends-with("paragraph.indent") {
    set par(first-line-indent: (amount: ezdoc-local-eval(value), all: true))
    body
  } else if path.ends-with("paragraph.spacing.lineHeight") {
    set par(leading: ezdoc-local-eval(value))
    body
  } else if path.ends-with("paragraph.align") {
    if value == "justify" {
      set par(justify: true)
      body
    } else if value == "left" {
      set align(left)
      body
    } else if value == "center" {
      set align(center)
      body
    } else if value == "right" {
      set align(right)
      body
    } else {
      ezdoc-unknown("invalid local-style align: " + value)
      body
    }
  } else if path.ends-with("style.size") {
    set text(size: ezdoc-local-eval(value))
    body
  } else if path.ends-with("style.weight") {
    set text(weight: ezdoc-local-eval(value))
    body
  } else if path.ends-with("style.colors.text") {
    set text(fill: rgb(value))
    body
  } else if path.ends-with("style.colors.background") {
    set text(background: rgb(value))
    body
  } else {
    ezdoc-unknown("local-style: " + path)
    body
  }
}
#let ezdoc-unknown(tag: "") = text(fill: rgb("#d00"))[ezdoc-unknown: #tag]
#set page(width: 210mm, height: 297mm, margin: (top: 34.58mm, right: 26mm, bottom: 32.58mm, left: 28mm), foreground: context place(bottom + center, dy: -15.58mm)[#text(font: ("Times New Roman", "仿宋_GB2312", "FangSong", "STFangsong"), size: 14pt, fill: rgb("#000000"))[#([— ] + [#ezdoc-num-page(here().page(), "arabic")] + [ —])]])
#set text(font: ("Times New Roman", "仿宋_GB2312", "FangSong", "STFangsong"), size: 16pt, weight: 400, fill: rgb("#000000"), top-edge: 0.75em, bottom-edge: -0.25em, cjk-latin-spacing: none, tracking: -0.207pt)
#set par(leading: 13.452pt, spacing: 13.452pt, first-line-indent: (amount: 2em, all: true), justify: true)
#set heading(numbering: ezdoc-num-h)
#show heading.where(level: 1): set text(font: ("Times New Roman", "方正小标宋_GBK", "方正小标宋简体", "FZXiaoBiaoSong-B05", "黑体", "SimHei", "STHeiti"), size: 22pt, weight: 400, fill: rgb("#000000"), top-edge: 0.75em, bottom-edge: -0.25em, cjk-latin-spacing: none, tracking: 0.1102pt)
#show heading.where(level: 1): set par(leading: 7.452pt, spacing: 0pt, first-line-indent: (amount: 0em, all: true))
#show heading.where(level: 1): set align(center)
#show heading.where(level: 1): it => {
  block(above: 0pt, below: 29.452pt, sticky: true)[#v(58.9039pt) #par[#if it.numbering != none [#counter(heading).display(it.numbering) ]#it.body]]
}
#show heading.where(level: 2): set text(font: ("Times New Roman", "黑体", "SimHei", "STHeiti", "Microsoft YaHei"), size: 16pt, weight: 400, fill: rgb("#000000"), top-edge: 0.75em, bottom-edge: -0.25em, cjk-latin-spacing: none, tracking: -0.207pt)
#show heading.where(level: 2): set par(leading: 13.452pt, spacing: 0pt, first-line-indent: (amount: 2em, all: true))
#show heading.where(level: 2): set align(left)
#show heading.where(level: 2): it => {
  block(above: 13.452pt, below: 13.452pt, sticky: true)[#par[#if it.numbering != none [#counter(heading).display(it.numbering) ]#it.body]]
}
#show heading.where(level: 3): set text(font: ("Times New Roman", "楷体_GB2312", "楷体", "KaiTi", "KaiTi_GB2312", "STKaiti"), size: 16pt, weight: 400, fill: rgb("#000000"), top-edge: 0.75em, bottom-edge: -0.25em, cjk-latin-spacing: none, tracking: -0.207pt)
#show heading.where(level: 3): set par(leading: 13.452pt, spacing: 0pt, first-line-indent: (amount: 2em, all: true))
#show heading.where(level: 3): set align(left)
#show heading.where(level: 3): it => {
  block(above: 13.452pt, below: 13.452pt, sticky: true)[#par[#if it.numbering != none [#counter(heading).display(it.numbering) ]#it.body]]
}
#show heading.where(level: 4): set text(font: ("Times New Roman", "仿宋_GB2312", "仿宋", "FangSong", "FangSong_GB2312", "STFangsong"), size: 16pt, weight: 400, fill: rgb("#000000"), top-edge: 0.75em, bottom-edge: -0.25em, cjk-latin-spacing: none, tracking: -0.207pt)
#show heading.where(level: 4): set par(leading: 13.452pt, spacing: 0pt, first-line-indent: (amount: 2em, all: true))
#show heading.where(level: 4): set align(left)
#show heading.where(level: 4): it => {
  block(above: 13.452pt, below: 13.452pt, sticky: true)[#par[#if it.numbering != none [#counter(heading).display(it.numbering) ]#it.body]]
}

= 关于印发《公文格式迁移等价锁》的通知
各省、自治区、直辖市人民政府，国务院各部委、各直属机构：

为验证规则引擎重构前后排版产物逐字节一致，现将「代表性文档」印发给你们，请结合实际认真贯彻执行。本段包含#strong[加粗]、#emph[斜体]、#raw("行内代码")与#link("https://example.com/spec?q=1&v=2")[外部链接]，另有自动链接 #link("https://example.org/auto")[https://example.org/auto] 供 linkify 验证。

英文与数字混排：The 2026 edition costs \$12.50 (about 3.5% off), see item \#4 in list \[A\] & 。特殊字符转义：\# \$ \* \_ \@ \\ \< \> “ ’。

== 一、总体要求
深入贯彻《党政机关公文格式》（GB/T 9704—2012）与《党政机关电子公文格式规范》（GB/T 33476—2016），确保「所见即所得」。

=== （一）分级标题
==== 1．四级标题正文
===== 五级标题（catchall 层级）
====== 六级标题
正文段落一，用于观察首行缩进与行距。 软换行后的同段文字（soft break）。

硬换行段落：第一行结尾有两个空格\
第二行继续。

== 二、块级元素
#enum[有序列表第一项
有序列表第二项，含#strong[加粗]
有序列表第三项
]
无序列表项甲（builtin 规则中被禁用，应降级）

无序列表项乙

引用块内容（builtin 规则中被禁用，应降级为正文）。

fn main() { println!("代码块在 builtin 规则中被禁用"); }


#line(length: 100%)
#table(columns: 2, [表头一], [表头二], [单元格 #emph[斜体]], [单元格 #link("https://example.com")[链接]], [跨行内容], [数字 123])
#image("assets/diagram.png")

== 三、局部样式容器
#ezdoc-local("content.style.colors.text", "#c00000")[容器内正文：颜色被局部覆盖。

]
#ezdoc-local("content.body.paragraph.indent", "0em")[#ezdoc-local("content.body.style.size", "18pt")[别名路径与多规则容器：本段无首行缩进且字号 18pt。

]]
== 四、长串与断行
A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A​A

以上长串用于验证 U+200B 断点插入。特此通知。

