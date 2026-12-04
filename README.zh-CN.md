# Inkwell

<p>
  <a href="https://github.com/iDevOrz/inkwell/actions/workflows/ci.yml"><img src="https://github.com/iDevOrz/inkwell/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI 状态"></a>
  <a href="https://github.com/iDevOrz/inkwell/actions/workflows/security-audit.yml"><img src="https://github.com/iDevOrz/inkwell/actions/workflows/security-audit.yml/badge.svg?branch=main" alt="依赖安全审计"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT 许可证"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-2024-000000?logo=rust" alt="Rust 2024 Edition"></a>
</p>

*Write, note, and think with AI.*

[English](README.md) | [简体中文](README.zh-CN.md)

Inkwell 是一个自托管的个人博客与私密笔记工作台，把写作、知识整理和 AI 协作放在一起。AI 的修改会作为附属于原文的待审版本提交，由作者决定是否应用和发布。

## 项目缘起

我先后用过 Jekyll、Hexo 和 Typecho 搭建博客，其中 Typecho 陪伴我的时间最长。近年来，PHP 及其周边依赖时有安全漏洞披露，也让我开始重新思考博客系统的长期维护方式；与此同时，传统博客的内容模型和编辑流程，也不太容易与 AI 自然地协作。

恰逢近几年「使用 Rust 重写一切」的风潮，便也跟风了一次：用 Rust 为自己重写一套博客与笔记系统。Inkwell 不是 Typecho 的兼容实现，而是围绕个人写作、私密笔记和 AI 协作重新设计的一次尝试。

## 特性

- **博客**：文章、独立页面、分类、标签、搜索、归档与评论审核
- **私密笔记**：笔记工作台、`[[Wiki 链接]]`、反向链接，以及笔记转文章
- **AI 协作**：通过 MCP 读取内容、处理批注、生成版本、预览差异；默认不能发布
- **顺畅写作**：Markdown、服务端代码高亮、Mermaid 图表、分屏编辑与实时预览
- **完整发布**：RSS、Atom、sitemap 和 Open Graph
- **自托管**：Rust 后端、Next.js 前端（内置 Askama 服务端渲染回退）、SQLite / PostgreSQL 与本地媒体存储
- **一致的界面**：Light、Dark、System 三种主题

## 文档

详细安装、配置和工作流请看[项目 Wiki](wiki/Home.md)：

- [安装与部署](wiki/Installation.md)
- [功能与编辑器](wiki/Features.md)
- [AI 协同改稿](wiki/AI-Collaboration.md)
- [MCP 配置与权限](wiki/MCP.md)
- [文章迁移](wiki/Migration.md)
- [开发指南](wiki/Development.md)

## 技术栈

Rust · Axum · Next.js · Askama · SQLite / PostgreSQL · MCP

Inkwell 参考 Typecho 的数据模型，但不兼容 Typecho 主题或插件。
