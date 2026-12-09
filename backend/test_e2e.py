"""Run isolated behavioral regression tests; never open the user's database."""
import unittest
from test_security import SecurityTests

if __name__ == "__main__":
    unittest.main()
