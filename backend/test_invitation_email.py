import os
import smtplib
import unittest
from unittest.mock import patch, MagicMock
from invitation_email import send_invitation, validate_email

class GmailTests(unittest.TestCase):
    def test_submission_uses_tls_and_single_recipient(self):
        with patch.dict(os.environ,{'COMMON_GMAIL_USER':'host@gmail.com','COMMON_GMAIL_APP_PASSWORD':'test-password'}), patch('invitation_email.smtplib.SMTP_SSL') as factory:
            smtp=factory.return_value.__enter__.return_value
            self.assertEqual(send_invitation('guest@example.com','https://chat.example/#invite=one')['status'],'submitted')
            self.assertEqual(factory.call_args.args,('smtp.gmail.com',465))
            self.assertTrue(factory.call_args.kwargs['context'].check_hostname)
            smtp.login.assert_called_once_with('host@gmail.com','test-password')
            message=smtp.send_message.call_args.args[0]
            self.assertEqual(message['To'],'guest@example.com')
            self.assertNotIn('test-password',str(message))

    def test_header_injection_and_provider_error_are_not_exposed(self):
        with self.assertRaises(ValueError): validate_email('a@b.com\r\nBcc: c@d.com')
        with patch.dict(os.environ,{'COMMON_GMAIL_USER':'host@gmail.com','COMMON_GMAIL_APP_PASSWORD':'test-password'}), patch('invitation_email.smtplib.SMTP_SSL',side_effect=smtplib.SMTPAuthenticationError(535,b'private provider diagnostic')):
            with self.assertRaisesRegex(ValueError,'Gmail did not confirm') as caught:
                send_invitation('guest@example.com','https://example.com')
            self.assertNotIn('private',str(caught.exception))

if __name__=='__main__': unittest.main()
