"""Gmail submission; credentials remain in the server environment, never in links."""
import os
import re
import smtplib
import ssl
from email.message import EmailMessage

def validate_email(address):
    if not isinstance(address, str) or len(address) > 254 or not re.fullmatch(r"[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,63}", address):
        raise ValueError('Enter one valid email address')
    return address

def gmail_settings():
    user = os.environ.get('COMMON_GMAIL_USER', '')
    password = os.environ.get('COMMON_GMAIL_APP_PASSWORD', '').replace(' ', '')
    if not user or not password:
        raise ValueError('Configure COMMON_GMAIL_USER and COMMON_GMAIL_APP_PASSWORD on the room host')
    return validate_email(user), password

def send_invitation(recipient, link):
    user, password = gmail_settings()
    recipient = validate_email(recipient)
    message = EmailMessage()
    message['From'], message['To'] = user, recipient
    message['Subject'] = 'Invitation to a Common chat room'
    message.set_content('You have been invited to join a Common room.\n\n' + link +
                        '\n\nThis single-use invitation expires in 24 hours. Only open it if you trust the sender.\n')
    try:
        with smtplib.SMTP_SSL('smtp.gmail.com', 465, timeout=30, context=ssl.create_default_context()) as smtp:
            smtp.login(user, password)
            smtp.send_message(message)
    except (OSError, smtplib.SMTPException) as error:
        # Provider replies can contain personal information; do not return them to clients.
        raise ValueError('Gmail did not confirm submission. Check the host credentials and connection, then retry.') from error
    return {'status': 'submitted', 'detail': 'Accepted by Gmail; inbox delivery is not yet confirmed'}
