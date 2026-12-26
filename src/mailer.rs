// MIT License
//
// Copyright (c) 2026 worksoup <https://github.com/worksoup/>
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

use getset2::Getset2;
use lettre::{Message, SmtpTransport, Transport, transport::smtp::authentication::Credentials};

use crate::config::EMailAccountConfig;

#[derive(Debug, Clone, Getset2)]
#[getset2(get_ref(pub))]
pub struct EMailer {
    sender_addr: lettre::Address,
    mailer: SmtpTransport,
}

impl EMailer {
    #[inline]
    pub fn new(
        EMailAccountConfig {
            server,
            uname,
            password,
            port,
        }: EMailAccountConfig,
    ) -> Result<Self, lettre::transport::smtp::Error> {
        let mut builder = SmtpTransport::from_url(server.as_str())?;
        if let Some(port) = port {
            builder = builder.port(port);
        }
        let sender_addr = uname
            .0
            .parse()
            .inspect_err(|e| {
                tracing::warn!(
                    "用户名（长度为 {}）无法解析为发送方信息：`{e}`, 发送可能失败。",
                    uname.0.len()
                )
            })
            .unwrap_or("no-reply@sl.server".parse().expect("字面值构建失败。"));
        let cred = Credentials::new(uname.0.clone(), password.0);
        Ok(Self {
            sender_addr,
            mailer: builder.credentials(cred).build(),
        })
    }

    #[inline]
    pub async fn send(
        &self,
        email: Message,
    ) -> Result<lettre::transport::smtp::response::Response, lettre::transport::smtp::Error> {
        let mailer = self.mailer.clone();
        tokio::task::spawn_blocking(move || mailer.send(&email))
            .await
            .expect("邮件发送阻塞任务意外出现 panic")
    }

    pub async fn send_alert(
        &self,
        to_addr: &lettre::Address,
        sender_name: &str,
        subject: &str,
        body: &str,
    ) {
        use lettre::message::Mailbox;
        match Message::builder()
            .from(Mailbox::new(
                Some(sender_name.to_owned()),
                self.sender_addr.clone(),
            ))
            .to(Mailbox::new(Some("管理员".to_owned()), to_addr.clone()))
            .subject(subject)
            .body(body.to_owned())
        {
            Ok(message) => {
                if let Err(e) = self.send(message).await {
                    tracing::error!("发送告警邮件 `{subject}` 出错: `{e}`.");
                }
            }
            Err(e) => tracing::error!("构建告警邮件 `{subject}` 出错: `{e}`."),
        }
    }
}

pub async fn try_send_alert(
    mailer: Option<&EMailer>,
    to_addr: Option<&lettre::Address>,
    sender_name: &str,
    subject: &str,
    body: &str,
) {
    match (mailer, to_addr) {
        (Some(mailer), Some(to_addr)) => {
            mailer.send_alert(to_addr, sender_name, subject, body).await;
        }
        (None, Some(_)) => tracing::warn!("无法发送告警邮件 `{subject}`：未配置 Mailer."),
        (Some(_), None) => tracing::warn!("无法发送告警邮件 `{subject}`：未配置告警收件人。"),
        (None, None) => tracing::warn!("无法发送告警邮件 `{subject}`：未配置 Mailer 与告警收件人。"),
    }
}
