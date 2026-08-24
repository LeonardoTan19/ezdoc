# 关于印发《公文格式迁移等价锁》的通知

各省、自治区、直辖市人民政府，国务院各部委、各直属机构：

为验证规则引擎重构前后排版产物逐字节一致，现将「代表性文档」印发给你们，请结合实际认真贯彻执行。本段包含**加粗**、*斜体*、`行内代码`与[外部链接](https://example.com/spec?q=1&v=2)，另有自动链接 https://example.org/auto 供 linkify 验证。

英文与数字混排：The 2026 edition costs $12.50 (about 3.5% off), see item #4 in list [A] & <B>。特殊字符转义：# $ * _ @ \ < > " '。

## 一、总体要求

深入贯彻《党政机关公文格式》（GB/T 9704—2012）与《党政机关电子公文格式规范》（GB/T 33476—2016），确保「所见即所得」。

### （一）分级标题

#### 1．四级标题正文

##### 五级标题（catchall 层级）

###### 六级标题

正文段落一，用于观察首行缩进与行距。
软换行后的同段文字（soft break）。

硬换行段落：第一行结尾有两个空格  
第二行继续。

## 二、块级元素

1. 有序列表第一项
2. 有序列表第二项，含**加粗**
3. 有序列表第三项

- 无序列表项甲（builtin 规则中被禁用，应降级）
- 无序列表项乙

> 引用块内容（builtin 规则中被禁用，应降级为正文）。

```rust
fn main() { println!("代码块在 builtin 规则中被禁用"); }
```

---

| 表头一 | 表头二 |
| ------ | ------ |
| 单元格 *斜体* | 单元格 [链接](https://example.com) |
| 跨行内容 | 数字 123 |

![示意图替代文字](assets/diagram.png)

## 三、局部样式容器

:::content.style.colors.text: '#c00000'

容器内正文：颜色被局部覆盖。

:::

:::bodyParagraphIndent: 0em; content.body.style.size: 18pt

别名路径与多规则容器：本段无首行缩进且字号 18pt。

:::

## 四、长串与断行

AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA

以上长串用于验证 U+200B 断点插入。特此通知。
