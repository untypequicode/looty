---
title: "Mail"
seoTitle: "Looty mail: read and write email next to your tasks"
description: "Connect your mailbox to Looty to read and write email beside tasks, documents and calendar, with passwords stored encrypted on your own instance."
---

Looty can show your mailbox next to your tasks, documents and calendar, so you do not have to switch apps.

Connect your mailbox with the details given by your mail provider. Passwords are stored encrypted on the instance. Your administrator decides whether the instance also sends notification emails (see [email for hosts](/docs/host/services/)).

## Create a task from an email

Open a message and press **Create a task**. The usual form opens with the subject, the text and the list of attachments: choose the board, the column and a due date, untick the files you do not need, then create. Nothing is created before that.

## Write to Looty

If your administrator has set up Looty's mailbox, you can also send or forward an email to it, from any mail app:

- **To a board**: a person who manages boards first turns on **Tasks by email** in *Board settings > Extensions*. Then open the board's menu and choose **Copy email address**. It looks like `looty+site@example.com` and never changes, even if the board is renamed.
- **To Looty's plain address**: the task goes to your default board, at first "To sort" in your personal space. You can change it in **Settings → Connections → Mail and GitHub**.

To find the plain address again, open **Tasks by email** in the Mail page. Save the ones you use often in your contacts.

The subject becomes the title, the text the description, and attachments are copied to the task. If something could not be kept, such as images in the text, the task's activity says so. **See the original email**, in the same place, shows you the whole message for as long as the instance keeps it (30 days by default). Only you can open it.

Looty recognises the address of your account once it is confirmed. If it is not, **Tasks by email** says so and sends you a link. To write from another one, add it in **Settings → Connections → Mail and GitHub** and open the link you receive.

### Emails to confirm

Anyone can put your address in the "From" field. When the mail server's signature does not prove that a message comes from you, Looty does not create the task: the message waits at the top of your inbox, where you create the task or ignore it. Without an answer it leaves the list after 14 days.

If all your emails end up there, your mail service does not sign them (DKIM) with the domain of your address. Write from another address, or ask whoever runs your mail service to turn that signature on.

### My email did not become a task

Looty checks its mailbox every minute. After that, look in this order:

1. **Your Looty inbox**: the email may be waiting for your confirmation.
2. **Your default board**: the task goes there when the address does not lead to a board where you can create tasks.
3. **The address you wrote from**: it must be listed in **Settings → Connections → Mail and GitHub**. Looty does not reply to unknown addresses. Once the address is confirmed, send your email again.
4. **The message**: automatic replies, bulk mail and messages over 35 MB are left out. At most 20 attachments are copied; the others are named on the task.

Otherwise, your administrator can see the reason in the list of refused emails.
